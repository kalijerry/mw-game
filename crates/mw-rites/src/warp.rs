//! 失稳累计计数、输出保护与批次操作判定。

use crate::RiteState;
use serde::{Deserialize, Serialize};

/// 跟踪失稳累计值与停机状态的工作台状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    lost: u32,
}
impl RiteState for Table {
    fn valid(&self) -> bool {
        true
    }
}
/// 拒绝执行或完成批次的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchRefuse {
    /// 失稳计数达到 40 已停机，须先稳定后再开工。
    Halted,
    /// 输出容器余量不足且未允许销毁多余产出。
    OutputProtected,
}
impl std::fmt::Display for BatchRefuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Halted => "失稳停机，需要稳谐砖",
            Self::OutputProtected => "输出保护",
        })
    }
}
/// 批次结算后的失稳告警级别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpNotice {
    /// 失稳计数处于 0..=19，无告警。
    None,
    /// 失稳计数处于 20..=39，发出预警。
    Warn,
    /// 失稳计数达到 40 及以上，停机。
    Stop,
}

impl Table {
    /// 返回当前累计失稳计数。
    pub fn counter(&self) -> u32 {
        self.lost
    }
    /// 当前是否允许启动新批次（失稳计数小于 40）。
    pub fn can_start(&self) -> bool {
        self.lost < 40
    }
    /// 稳定工作台，将累计失稳计数清零。
    pub fn stabilize(&mut self) {
        self.lost = 0
    }
    /// 擦拭布预留接口：当前无效果，不清除失稳计数。
    pub fn wipe_cloth(&mut self) {}
    /// tank_room is free space before this batch. The host commits the tank fill on success.
    pub fn on_craft(
        &mut self,
        destroyed_free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        if !self.can_start() {
            return Err(BatchRefuse::Halted);
        }
        self.finish_started(destroyed_free, destroy_allowed, tank_room)
    }
    /// Already running batches finish even if another one has halted new starts.
    pub fn finish_started(
        &mut self,
        free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        let lost = free.saturating_sub(tank_room);
        if lost > 0 && !destroy_allowed {
            return Err(BatchRefuse::OutputProtected);
        }
        self.lost = self.lost.saturating_add(lost);
        Ok(match self.lost {
            0..=19 => WarpNotice::None,
            20..=39 => WarpNotice::Warn,
            _ => WarpNotice::Stop,
        })
    }
}
