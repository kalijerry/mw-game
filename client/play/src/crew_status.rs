//! 指挥台工程队只读状态快照（在线飞行机/工程车数量、剩余格数与当前缺料清单）。
use crate::game::VoxelGame;

/// 俯视指挥台工程队状态卡只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrewStatusView {
    /// 当前活跃飞行机数量。
    pub air_online: usize,
    /// 当前活跃工程车数量。
    pub ground_online: usize,
    /// 队列中尚未完成的施工格数。
    pub remaining: usize,
    /// 一键搭建当前缺少的前若干项材料 `(名称, 缺量)`。
    pub missing: Vec<(String, u32)>,
}

impl VoxelGame {
    /// 读取当前维度工程队在线数、剩余格数与缺料状态（只读，不推进模拟）。
    #[must_use]
    pub fn crew_status(&self) -> CrewStatusView {
        #[cfg(feature = "factory")]
        let missing = self.megabuild_missing().into_iter().take(4).collect();
        #[cfg(not(feature = "factory"))]
        let missing = Vec::new();
        CrewStatusView {
            air_online: self.crew_drones().count(),
            ground_online: self.crew_trucks().count(),
            remaining: self.crew_remaining(),
            missing,
        }
    }
}
