//! 防线试炼的常量、波次配置、阶段枚举、刷怪指令与事件类型。

use crate::Affix;
use mw_coord::Coord;

/// 试炼实体编号保留起始值，避免与宿主分配的低位实体编号冲突。
pub const TRIAL_ENTITY_BASE_ID: u64 = 1 << 40;
/// 默认准备倒计时（游戏毫秒）。
pub const TRIAL_PREP_MS: u64 = 3_000;
/// 默认单波间隔时长（游戏毫秒）。
pub const TRIAL_WAVE_MS: u64 = 20_000;
/// 默认全员离场撤退宽限（游戏毫秒）。
pub const TRIAL_LEAVE_GRACE_MS: u64 = 10_000;
/// 默认首领狂暴超时（游戏毫秒）。
pub const TRIAL_BOSS_ENRAGE_MS: u64 = 90_000;
/// 默认试炼场半径（格）。
pub const TRIAL_ARENA_RADIUS: u32 = 32;
/// 默认首领基础生命。
pub const TRIAL_BOSS_BASE_HP: u32 = 60;
/// 默认首领生物种类（须已登记在 `mobs.json`）。
pub const TRIAL_BOSS_KIND: &str = "base:mob_glider";
/// 每次通关基础奖励。
pub const CLEAR_REWARD: &[(&str, u32)] = &[("base:bone", 6), ("base:chitin", 3)];
/// 首次通关额外奖励（全档仅发放一次）。
pub const FIRST_CLEAR_BONUS: &[(&str, u32)] = &[("base:membrane", 4), ("base:chitin", 4)];

/// 单波刷怪配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveSpec {
    /// 本波刷怪预算数量。
    pub budget: u32,
    /// 本波持续时长（游戏毫秒）。
    pub duration_ms: u64,
    /// 本波普通怪基础生命值。
    pub base_hp: u32,
    /// 本波可选刷出的生物种类池。
    pub mob_pool: &'static [&'static str],
}

/// 默认三波配置（完成后召唤首领）。
pub const DEFAULT_WAVES: &[WaveSpec] = &[
    WaveSpec {
        budget: 3,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 10,
        mob_pool: &["base:mob_wanderer", "base:mob_slinger"],
    },
    WaveSpec {
        budget: 5,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 14,
        mob_pool: &["base:mob_slinger", "base:mob_crawler"],
    },
    WaveSpec {
        budget: 7,
        duration_ms: TRIAL_WAVE_MS,
        base_hp: 18,
        mob_pool: &["base:mob_crawler", "base:mob_lurker", "base:mob_burrower"],
    },
];

/// 试炼失败或中止原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailReason {
    /// 参战者全灭或防守失败。
    Defeated,
    /// 全员离场超过宽限期。
    Retreated,
    /// 首领战超过狂暴时限。
    TimedOut,
}

/// 试炼当前阶段。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TrialPhase {
    /// 未开启或等待下一次试炼。
    #[default]
    Idle,
    /// 开战前准备倒计时阶段。
    Prep {
        /// 当前试炼场次编号。
        run_id: u64,
        /// 第一波启动的游戏时刻（毫秒）。
        next_at_ms: u64,
    },
    /// 普通波次进行中。
    Wave {
        /// 当前试炼场次编号。
        run_id: u64,
        /// 当前 1-based 波次序号。
        index: u32,
        /// 本场总波数。
        total: u32,
        /// 下一波或首领启动的游戏时刻（毫秒）。
        next_at_ms: u64,
    },
    /// 首领战阶段。
    Boss {
        /// 当前试炼场次编号。
        run_id: u64,
        /// 首领实体编号。
        boss_id: u64,
        /// 当前首领阶段（1–3）。
        phase: u8,
        /// 首领拥有的精英词缀。
        affixes: Vec<Affix>,
        /// 狂暴超时判负的游戏时刻（毫秒）。
        enrage_at_ms: u64,
    },
    /// 通关胜利终态。
    Victory {
        /// 试炼场次编号。
        run_id: u64,
        /// 胜利时刻（毫秒）。
        at_ms: u64,
        /// 是否为全档首次通关。
        first_clear: bool,
    },
    /// 失败或中止终态。
    Failed {
        /// 试炼场次编号。
        run_id: u64,
        /// 失败时刻（毫秒）。
        at_ms: u64,
        /// 失败原因。
        reason: FailReason,
    },
}

/// 试炼发出的确定性刷怪指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnOrder {
    /// 分配的试炼实体编号。
    pub entity_id: u64,
    /// 所属波次序号（首领护卫为 `99`）。
    pub wave: u32,
    /// 生物种类标识。
    pub kind: String,
    /// 刷出世界格坐标。
    pub pos: [Coord; 3],
    /// 基础生命值。
    pub base_hp: u32,
    /// 是否为本场首领。
    pub is_boss: bool,
    /// 附加的精英词缀列表。
    pub affixes: Vec<Affix>,
}

/// 试炼结算奖励账本条目（按 `run_id` 幂等登记与领取）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialReward {
    /// 对应的试炼场次编号。
    pub run_id: u64,
    /// 是否包含首次通关额外奖励。
    pub first_clear: bool,
    /// 应发放的 `(物品标识, 数量)` 列表。
    pub items: Vec<(String, u32)>,
    /// 是否已被领取。
    pub claimed: bool,
}

/// 推进过程中产生的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialEvent {
    /// 新波次开始。
    WaveStarted {
        /// 试炼场次编号。
        run_id: u64,
        /// 启动的波次序号。
        wave: u32,
        /// 本场总波数。
        total: u32,
        /// 触发时刻（毫秒）。
        at_ms: u64,
    },
    /// 请求宿主刷出一个试炼实体。
    SpawnRequested(SpawnOrder),
    /// 首领血量跨过阈值进入新阶段。
    BossPhaseChanged {
        /// 试炼场次编号。
        run_id: u64,
        /// 首领实体编号。
        boss_id: u64,
        /// 切换后的阶段编号（2 或 3）。
        phase: u8,
        /// 触发时刻（毫秒）。
        at_ms: u64,
    },
    /// 试炼通关结算。
    Cleared {
        /// 试炼场次编号。
        run_id: u64,
        /// 是否为全档首次通关。
        first_clear: bool,
        /// 结算时刻（毫秒）。
        at_ms: u64,
        /// 需由宿主清理的残留试炼实体编号。
        cleanup_ids: Vec<u64>,
    },
    /// 试炼失败或撤退中止。
    Failed {
        /// 试炼场次编号。
        run_id: u64,
        /// 失败原因。
        reason: FailReason,
        /// 结算时刻（毫秒）。
        at_ms: u64,
        /// 需由宿主清理的残留试炼实体编号。
        cleanup_ids: Vec<u64>,
    },
}
