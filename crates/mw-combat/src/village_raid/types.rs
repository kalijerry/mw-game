//! 村落劫掠攻防状态机的常量、触发区域、阶段、奖励与步骤事件类型。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 活跃村落默认触发半径（世界格）。
pub const DEFAULT_RAID_TRIGGER_RADIUS: u64 = 64;
/// 每波战间默认备战刻数（15 秒 @ 20 TPS）。
pub const DEFAULT_RAID_PREPARE_TICKS: u32 = 300;
/// 劫掠默认总超时刻数（40 分钟 @ 20 TPS）。
pub const DEFAULT_RAID_TIMEOUT_TICKS: u64 = 48_000;
/// 村落英雄默认持续刻数（40 分钟 @ 20 TPS）。
pub const VILLAGE_HERO_BASE_DURATION_TICKS: u64 = 48_000;
/// 折扣万分比分母（100%）。
pub const DISCOUNT_BPS_SCALE: u32 = 10_000;
/// 村落英雄最高交易折扣万分比（55%）。
pub const MAX_DISCOUNT_BPS: u16 = 5_500;

/// 村落触发区域描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidTriggerArea {
    /// 村落中心世界格坐标。
    pub center: [Coord; 3],
    /// 触发劫掠的球形边界半径（世界格）。
    pub radius: u64,
    /// 当前村落是否仍处于活跃有效状态。
    pub active_village: bool,
}

/// 劫掠攻防阶段状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaidPhase {
    /// 波次开始前的备战倒计时阶段。
    Preparing {
        /// 距离本波开战的剩余游戏刻数。
        prepare_remaining_ticks: u32,
    },
    /// 当前波次交战阶段。
    Active {
        /// 本波敌方总数量。
        wave_total_enemies: u32,
        /// 本波尚未被击败的剩余敌方数量。
        enemies_remaining: u32,
    },
    /// 守城胜利终态。
    Victory,
    /// 村落失守失败终态。
    Defeat,
    /// 超过总时长限制的超时终态。
    Expired,
}

/// 守城胜利后授予参战玩家的村落英雄奖励。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageHeroReward {
    /// 奖励等级（与不祥征兆等级 `1..=5` 对应）。
    pub level: u8,
    /// 增益持续游戏刻数。
    pub duration_ticks: u64,
    /// 交易折扣万分比（上限 `MAX_DISCOUNT_BPS`）。
    pub discount_bps: u16,
    /// 是否授予职业赠礼领取资格。
    pub grant_occupation_gift: bool,
}

/// 推进状态机后向宿主报告的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaidStepEvent {
    /// 本次推进无阶段迁移事件。
    None,
    /// 指定波次结束备战正式开战。
    WaveStarted {
        /// 启动的 1-based 波次序号。
        wave: u8,
        /// 本波敌方总数量。
        total_enemies: u32,
    },
    /// 当前波次清场并转入下一波备战。
    WaveCleared {
        /// 刚刚清空的波次序号。
        cleared_wave: u8,
        /// 即将开始备战的下一波序号。
        next_wave: u8,
    },
    /// 全部波次清空并结算村落英雄奖励。
    Victory(VillageHeroReward),
    /// 村落覆灭导致劫掠失败。
    Defeat,
    /// 劫掠超时结束。
    Expired,
}
