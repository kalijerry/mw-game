//! 传送到新位置后，头顶那格的区块没到之前玩家原地等着（原单机用例，#3351）。
use glam::{DVec3, Vec3};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("不能生成空气占位")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

#[test]
fn teleport_waits_when_upper_head_cell_is_unloaded() {
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..Default::default()
    };
    let mut g = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(Pending),
        Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap();
    // 脚在下面区块的最高一格，头在上面的区块里。
    let target = [2.5, 15.0, 3.5];
    g.apply_remote_spawn(target);
    g.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    g.frame(&FrameInput::default(), 0.0);
    assert!(!g.remote_ready(), "头顶格未加载时不应提前结束传送");
    assert_eq!(g.player().body.pos, DVec3::from_array(target));
    g.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    assert!(g.remote_ready());
}
