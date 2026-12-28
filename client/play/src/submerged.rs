//! 查询镜头所在的液体。干船舱由游戏局判断，液面和光照从当前维度的场景视图取。
use crate::VoxelGame;
use mw_scene::voxel::submerged::Submerged;
use mw_world::Coord;

impl VoxelGame {
    /// 这一格里的液体表面有多高；不是液体或没加载时为 `None`。
    pub fn liquid_top(&self, at: [Coord; 3]) -> Option<f32> {
        self.world_view().liquid_top(at)
    }

    /// `eye` 在水里时给出头顶的水；在空气里、没进水的船舱里或岩浆这类不透光的液体里为 `None`。
    pub fn submerged_at(&self, eye: glam::DVec3) -> Option<Submerged> {
        self.world_view()
            .submerged_at(eye, || self.in_dry_hull(eye))
    }

    /// 镜头 `eye` 是否浸在熔岩里（用于橙红色遮罩与极短可视距离）。
    pub fn head_in_lava(&self, eye: glam::DVec3) -> bool {
        self.world_view().head_in_lava(eye)
    }
}
