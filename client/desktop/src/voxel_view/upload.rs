//! 原后端的上传适配。场景提取与图形资源更新分开，离屏工具也复用这里。
use glam::DVec3;
use mw_graphics::Renderer;
use mw_play::{FrameOutput, VoxelGame};
use mw_scene::delivery::Changes;

pub(crate) fn extract(game: &mut VoxelGame, out: &mut FrameOutput, sight: f32) -> Changes {
    Changes {
        liquids: (!out.meshes.is_empty()).then(|| game.liquid_tiles()),
        removed: std::mem::take(&mut out.removed),
        meshes: std::mem::take(&mut out.meshes),
        spaces: game.space_draws(out.camera.eye, sight),
        hulls: game.dry_hulls(),
    }
}

/// 旧离屏工具仍可在上传后读取网格。
pub(crate) fn upload(gpu: &mut Renderer, game: &mut VoxelGame, out: &mut FrameOutput) -> bool {
    gpu.follow(out.camera.eye);
    crate::probe::timed("upload.grid", || crate::voxel_grid::update(gpu, game, out));
    let sight = gpu.voxels().map_or(0., |(v, _)| v.fog[1]);
    let changes = extract(game, out, sight);
    let news = changes.spaces.frames.iter().any(|s| !s.meshes.is_empty());
    apply(gpu, out.camera.eye, &changes, false);
    out.meshes = changes.meshes;
    news
}

pub(crate) fn apply(gpu: &mut Renderer, eye: DVec3, out: &Changes, full: bool) -> bool {
    if let Some((voxels, device)) = gpu.voxels() {
        if full {
            voxels.clear();
        }
        crate::probe::timed("upload.chunks", || {
            if !out.removed.is_empty() {
                crate::trace::window::timed("upload.chunks.remove", || {
                    for key in out.removed.iter().copied() {
                        voxels.remove(key.map(i64::from));
                    }
                });
            }
            if let Some(tiles) = &out.liquids {
                crate::trace::window::timed("upload.chunks.known_liquids", || {
                    voxels.know_liquids(tiles);
                });
            }
            voxels.upload(device, &out.meshes);
        });
        for &id in &out.spaces.gone {
            voxels.remove_space(id);
        }
        voxels.set_dry_hulls(&out.hulls, eye);
        for s in &out.spaces.frames {
            s.removed
                .iter()
                .for_each(|k| voxels.remove_space_chunk(s.id, *k));
            if let Some(ring) = s.bend {
                voxels.bend_space(device, s.id, ring);
            }
            voxels.upload_space(device, s.id, &s.meshes);
            if s.hidden {
                voxels.hide_space(s.id);
            } else {
                voxels.place_space(device, s.id, s.place, s.cut);
            }
        }
        return true;
    }
    false
}
