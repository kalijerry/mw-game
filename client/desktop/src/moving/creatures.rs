//! 生物交给渲染器：能合批的只交姿势，其余照旧逐顶点拼成网格。

use mw_graphics::Renderer;
use mw_scene::voxel::actor_mesh::{actor_meshes, ActorDraw};
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd};
use mw_scene::voxel::ChunkMesh;

/// 合批用的造型库和这一帧的姿势。
#[derive(Default)]
pub struct Creatures {
    herd: Herd,
    frame: CreatureFrame,
}

impl Creatures {
    /// 合批的当场交给 `gpu`，返回其余生物的网格。`gpu` 为空或它的着色器不会合批时，全部拼成网格。
    pub fn show(
        &mut self,
        gpu: Option<&mut Renderer>,
        draws: &[ActorDraw],
        eye: [f64; 3],
        revision: u64,
    ) -> Vec<ChunkMesh> {
        let voxels = gpu.and_then(Renderer::voxels);
        let Some((voxels, device)) = voxels.filter(|(v, _)| v.draws_creatures()) else {
            return actor_meshes(draws, revision);
        };
        let mirror = voxels.mirror_reach(eye);
        let rest = self.herd.pose(draws, mirror, revision, &mut self.frame);
        voxels.set_creatures(device, &self.herd, &self.frame);
        actor_meshes(rest, revision)
    }
}

#[cfg(test)]
mod tests;
