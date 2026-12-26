//! 生物交给渲染器：能合批的只交姿势，其余照旧逐顶点拼成网格。

use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actor_mesh::{actor_meshes, ActorDraw};
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd};
use mw_scene::voxel::monitor::{self, Monitor};
use mw_scene::voxel::ChunkMesh;

/// 合批用的造型库和这一帧的姿势。
#[derive(Default)]
pub struct Creatures {
    herd: Herd,
    frame: CreatureFrame,
    detail_eyes: Vec<[f64; 3]>,
}

impl Creatures {
    fn fill_detail_eyes(&mut self, eye: [f64; 3], monitors: &[Monitor]) {
        self.detail_eyes.clear();
        self.detail_eyes.push(eye);
        let reach_sq = (f64::from(monitor::REACH) + 1.) * (f64::from(monitor::REACH) + 1.);
        for m in monitors.iter().filter(|m| m.live) {
            let screen = m.cell.map(|v| v as f64 + 0.5);
            let dist_sq: f64 = (0..3).map(|i| (screen[i] - eye[i]).powi(2)).sum();
            if dist_sq <= reach_sq {
                let cam = m.camera.map(|v| v as f64 + 0.5);
                if !self.detail_eyes.contains(&cam) {
                    self.detail_eyes.push(cam);
                }
            }
        }
    }

    /// 零克隆路径：能合批的生物直接以借用输入交给 `herd` 并上传给 `gpu`，其余拼成网格返回。
    #[allow(clippy::too_many_arguments)]
    pub fn show_game(
        &mut self,
        gpu: Option<&mut Renderer>,
        game: &VoxelGame,
        actors: &[ActorRenderInstance],
        kept: &[usize],
        anims: &[ActorAnim],
        eye: [f64; 3],
        monitors: &[Monitor],
        revision: u64,
    ) -> Vec<ChunkMesh> {
        let mirror = gpu.as_deref().and_then(|r| r.creature_mirror_reach(eye));
        let voxels = gpu.and_then(Renderer::voxels);
        let Some((voxels, device)) = voxels.filter(|(v, _)| v.draws_creatures()) else {
            let draws = game.actor_draws_selected(actors, kept, anims);
            return actor_meshes(&draws, revision);
        };
        self.fill_detail_eyes(eye, monitors);
        let rest = game.pose_actors(
            actors,
            kept,
            anims,
            &mut self.herd,
            mirror,
            &self.detail_eyes,
            revision,
            &mut self.frame,
        );
        voxels.set_creatures(device, &self.herd, &self.frame);
        actor_meshes(&rest, revision)
    }

    /// 合批的当场交给 `gpu`，返回其余生物的网格。`gpu` 为空或它的着色器不会合批时，全部拼成网格。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn show(
        &mut self,
        gpu: Option<&mut Renderer>,
        draws: &[ActorDraw],
        eye: [f64; 3],
        monitors: &[Monitor],
        revision: u64,
    ) -> Vec<ChunkMesh> {
        let mirror = gpu.as_deref().and_then(|r| r.creature_mirror_reach(eye));
        let voxels = gpu.and_then(Renderer::voxels);
        let Some((voxels, device)) = voxels.filter(|(v, _)| v.draws_creatures()) else {
            return actor_meshes(draws, revision);
        };
        self.fill_detail_eyes(eye, monitors);
        let rest = self
            .herd
            .pose(draws, mirror, &self.detail_eyes, revision, &mut self.frame);
        voxels.set_creatures(device, &self.herd, &self.frame);
        actor_meshes(rest, revision)
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests;
