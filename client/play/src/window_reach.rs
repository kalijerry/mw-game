//! 开着的方块窗口还够不够得着。
use crate::game::VoxelGame;
use mw_world::body::cells_of;
use mw_world::BlockPos;

/// 开窗时按准星射线量到表面，这里按最近一点量，多给半格免得边缘上来回关。
const SLACK: f64 = 0.5;

impl VoxelGame {
    /// `pos` 那个方块（整机算上它占的每一格）是否已经超出眼睛的触达距离。
    /// 载具和大环上的方块用自己的坐标，量不了，一律算够得着。
    pub fn out_of_reach(&self, pos: BlockPos) -> bool {
        if crate::pockets::pocketed(pos).is_some() {
            return false;
        }
        let eye = self.player().body.eye();
        let limit = f64::from(self.player().cfg.reach) + SLACK;
        let near = |cell: BlockPos| {
            let lo = glam::DVec3::new(cell.x as f64, cell.y as f64, cell.z as f64);
            eye.distance(eye.clamp(lo, lo + glam::DVec3::ONE)) <= limit
        };
        let block = self.block(pos);
        let mut others = block
            .into_iter()
            .flat_map(|b| cells_of(self.registry(), pos, b));
        !near(pos) && !others.any(near)
    }
}
