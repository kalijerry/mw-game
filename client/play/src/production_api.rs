//! 只读诊断：底座快照。

use crate::base_state::BaseSnapshot;
use crate::game::VoxelGame;

impl VoxelGame {
    /// 底座只读摘要（无工厂依赖）。
    pub fn base_snapshot(&self) -> BaseSnapshot {
        self.dim
            .simulation
            .state()
            .base
            .snapshot(self.dim.simulation.now_ms())
    }
}
