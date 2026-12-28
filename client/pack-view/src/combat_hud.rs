//! 战斗包向客户端提供的只读数据。

/// 精英目标只读快照（用于顶部居中精英血条）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EliteTargetView {
    /// 目标本地化显示名。
    pub name: String,
    /// 词缀短标识列表（如 `base:affix_sturdy`）。
    pub affixes: Vec<String>,
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值。
    pub max_hp: u32,
}

/// 试炼波次与首领阶段只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialHudPhase {
    /// 准备阶段（倒计时毫秒）。
    Prep {
        /// 距首波开始的剩余游戏毫秒。
        remaining_ms: u64,
    },
    /// 波次进攻阶段（当前波、总波数、剩余毫秒）。
    Wave {
        /// 当前波序号（`1` 起算）。
        index: u32,
        /// 总波数。
        total: u32,
        /// 距下一波或首领降临的剩余游戏毫秒。
        remaining_ms: u64,
    },
    /// 首领阶段（当前阶段、生命、词缀与狂暴剩余毫秒）。
    Boss {
        /// 当前阶段（`1` 起算）。
        phase: u8,
        /// 当前生命值。
        hp: u32,
        /// 最大生命值。
        max_hp: u32,
        /// 词缀短标识列表。
        affixes: Vec<String>,
        /// 距狂暴超时的剩余游戏毫秒。
        enrage_remaining_ms: u64,
    },
}

/// 战斗试炼通关结算只读摘要（按 `run_id` 幂等触发弹窗）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatVictorySummary {
    /// 本次试炼场次编号。
    pub run_id: u64,
    /// 是否为当前存档首次通关。
    pub first_clear: bool,
    /// 通关游戏时刻（毫秒）。
    pub cleared_at_ms: u64,
    /// 累计击倒敌人数。
    pub kills: u64,
    /// 本场次奖励物品总件数。
    pub reward_items: u32,
}
