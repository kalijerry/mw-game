//! 将 GPU 接收的地形网格及流式阶段变化同步到会话诊断。

use crate::render_host::RenderHost;
use mw_net::NetSession;
use mw_play::VoxelGame;
use mw_scene::voxel::ChunkMesh;
use mw_world::Coord;

/// 加载页在消费第一批区块前挂接，游戏里跟随开发者开关。
pub(super) fn begin_chunk_diag(game: &mut VoxelGame, net: Option<&NetSession>, hosting: bool) {
    crate::probe::session(net, hosting);
    let on = net.is_some_and(|n| n.chunk_diag().is_enabled());
    if game.chunk_diag_enabled() != on {
        game.set_chunk_diag_enabled(on);
    }
}

/// 在真正提交网格之后，把本帧的阶段变化和卸载一起交给现场记录。
pub(super) fn sync_chunk_diag(
    game: &mut VoxelGame,
    net: Option<&NetSession>,
    gpu: &mut dyn RenderHost,
    meshes: &[ChunkMesh],
) {
    sync_chunk_diag_with(game, net, meshes, |meshes| {
        let Some(renderer) = gpu.as_wgpu_mut() else {
            return meshes.iter().map(|m| m.key).collect();
        };
        let Some((voxels, _)) = renderer.voxels() else {
            return Vec::new();
        };
        meshes
            .iter()
            .filter_map(|m| voxels.has_uploaded_chunk(m.key).then_some(m.key))
            .collect()
    });
}

pub(super) fn sync_chunk_diag_with(
    game: &mut VoxelGame,
    net: Option<&NetSession>,
    meshes: &[ChunkMesh],
    uploaded: impl FnOnce(&[ChunkMesh]) -> Vec<[Coord; 3]>,
) {
    let Some(diag) = net.map(NetSession::chunk_diag) else {
        return;
    };
    if !game.chunk_diag_enabled() {
        return;
    }
    diag.set_radii(
        game.view_distance().max(0) as u32,
        game.vertical_view().max(0) as u32,
    );
    if !meshes.is_empty() {
        game.mark_chunks_uploaded(&uploaded(meshes));
    }
    let updates: Vec<_> = game
        .drain_chunk_diag_events()
        .into_iter()
        .map(|ev| match ev {
            mw_stream::StreamDiagEvent::Stage(pos, st) => (pos, Some(map_stream_stage(st))),
            mw_stream::StreamDiagEvent::Removed(pos) => (pos, None),
        })
        .collect();
    diag.apply_updates(&updates);
}

const fn map_stream_stage(st: mw_stream::StreamChunkStage) -> mw_net::optrace::chunks::ChunkStage {
    use mw_net::optrace::chunks::ChunkStage as Net;
    use mw_stream::StreamChunkStage as Stream;
    match st {
        Stream::Unrequested => Net::Unrequested,
        Stream::Requested => Net::Requested,
        Stream::Generating => Net::Generating,
        Stream::Received => Net::Received,
        Stream::WaitLight => Net::WaitLight,
        Stream::WaitMesh => Net::WaitMesh,
        Stream::WaitUpload => Net::WaitUpload,
        Stream::Shown => Net::Shown,
    }
}
