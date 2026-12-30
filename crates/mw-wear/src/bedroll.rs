//! 睡袋展开回收、多数入睡判定与跳过夜晚至清晨的时间计算。
use crate::WearState;
use serde::{Deserialize, Serialize};

/// 参与入睡判定的玩家状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sleeper {
    /// 玩家唯一标识。
    pub id: u64,
    /// 是否处于暂离状态；暂离玩家不计入多数判定分母。
    pub afk: bool,
    /// 是否已上床或使用睡袋入睡。
    pub in_bed: bool,
}
impl WearState for Sleeper {}
/// 判断非暂离玩家中是否有严格过半数处于入睡状态。
pub fn majority_asleep(players: &[Sleeper]) -> bool {
    let active = players.iter().filter(|p| !p.afk);
    active.clone().filter(|p| p.in_bed).count() > active.count() / 2
}
/// 计算跳过至清晨需一次性推进到共享生产与昼夜时钟的毫秒数。
///
/// 已到清晨或时钟参数无效（`morning_at_ms >= day_len_ms`）时返回 `0`。
pub fn skip_to_morning(now_ms: u64, day_len_ms: u64, morning_at_ms: u64) -> u64 {
    if morning_at_ms >= day_len_ms {
        return 0;
    }
    let t = now_ms % day_len_ms;
    if t <= morning_at_ms {
        morning_at_ms - t
    } else {
        day_len_ms - t + morning_at_ms
    }
}

/// 便携睡袋的放置状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roll {
    /// 睡袋当前是否仍留在地面上。
    pub placed_on_ground: bool,
}
impl WearState for Roll {}
impl Roll {
    /// 展开睡袋并置于地面。
    pub fn unfold() -> Self {
        Self {
            placed_on_ground: true,
        }
    }
    /// 起床后更新睡袋状态；背包已满时留在地面，否则收回。
    pub fn wake(self, inventory_full: bool) -> Self {
        wake_return(inventory_full)
    }
}
/// 根据起床时背包是否已满，返回睡袋的去向状态。
pub fn wake_return(inventory_full: bool) -> Roll {
    Roll {
        placed_on_ground: inventory_full,
    }
}
