//! 魔法玩法包只读 HUD 进度汇总、失稳预警与通关结算状态。
//!
//! 本模块对齐 `mw-mod-magic` 的 `victory`、`warp_guard` 与 `research_progress`
//! 只读快照结构，不引入额外依赖，且不改动任何权威模拟规则。

use mw_mod_magic::{
    MagicVictoryInput, MagicVictorySnapshot, MilestoneTracker, StableRunTracker, WarpView,
    ALL_MILESTONE_EVENTS, GROW_MIN_FIELD_PCT, MAGIC_VICTORY_CRITERIA_COUNT, STABLE_RUN_TARGET_MS,
    VICTORY_HIGH_RITUAL_COUNT, VICTORY_LIFE_CORE_TIER, VICTORY_MIN_MILESTONES,
    VICTORY_MIN_SURVEYED_ZONES, WARP_STOP_AT, WARP_WARN_AT,
};

/// 魔法失稳告警等级（与 `mw_mod_magic::WarpView` 阈值语义一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MagicWarpSeverity {
    /// 正常运转。
    #[default]
    Normal,
    /// 达预警阈值，建议投入稳谐砖。
    Warn,
    /// 达停机阈值，新批次已阻断。
    Stop,
}

/// 魔法主线首次通关时的只读结算汇总。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MagicVictorySummary {
    /// 首次通关登记的游戏毫秒时刻。
    pub settled_at_ms: u64,
    /// 已锁存达成的通关条件数。
    pub completed_count: u8,
    /// 通关条件总数。
    pub total_count: u8,
    /// 已完成的核心研究节点数。
    pub research_done: usize,
    /// 核心研究节点总数。
    pub research_total: usize,
    /// 已达成的主线里程碑数。
    pub milestones_done: usize,
    /// 主线里程碑总数。
    pub milestones_total: usize,
}

/// 客户端持有的只读魔法玩法包进度与预警快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MagicHudState {
    /// 是否已收到至少一份魔法状态同步。
    pub synced: bool,
    /// 当前区域谐场占比（`0..=100`）。
    pub field_pct: u8,
    /// 谐场过低警告阈值（取自 `GROW_MIN_FIELD_PCT`）。
    pub field_low_threshold: u8,
    /// 已完成的核心研究节点数。
    pub research_done: usize,
    /// 核心研究节点总数。
    pub research_total: usize,
    /// 已完成有效读数的谐场区数。
    pub surveyed_zones: usize,
    /// 谐场勘测目标区数。
    pub surveyed_total: usize,
    /// 是否已完成共振晶注谐。
    pub crystal_infused: bool,
    /// 生质祭坛核心当前最高档位。
    pub life_core_tier: u8,
    /// 生质祭坛核心目标档位。
    pub life_core_tier_target: u8,
    /// 已完成的高阶仪式次数。
    pub high_rituals_done: u32,
    /// 高阶仪式目标次数。
    pub high_rituals_target: u32,
    /// 已达成的主线里程碑数量。
    pub milestones_done: usize,
    /// 主线里程碑目标数量。
    pub milestones_total: usize,
    /// 当前已连续无失稳的毫秒数。
    pub stable_run_ms: u64,
    /// 稳态运转目标时长（毫秒）。
    pub stable_run_target_ms: u64,
    /// 是否已达成稳态运转里程碑。
    pub stable_run_done: bool,
    /// 当前累计失稳计数。
    pub warp_counter: u32,
    /// 失稳预警阈值。
    pub warp_warn_at: u32,
    /// 失稳停机阈值。
    pub warp_stop_at: u32,
    /// 是否允许开始新批次。
    pub warp_can_start: bool,
    /// 当前失稳告警等级。
    pub warp_severity: MagicWarpSeverity,
    /// 五项通关条件的单调锁存标记。
    pub victory_latched: [bool; 5],
    /// 已锁存达成的条件数。
    pub victory_completed: u8,
    /// 通关条件总数。
    pub victory_total: u8,
    /// 是否已完成一次通关登记。
    pub victory_settled: bool,
    /// 首次通关登记的游戏毫秒时刻。
    pub victory_settled_at_ms: Option<u64>,
    /// 当前存档是否已弹出过魔法通关结算浮层。
    pub victory_shown: bool,
}

impl Default for MagicHudState {
    fn default() -> Self {
        Self {
            synced: false,
            field_pct: 100,
            field_low_threshold: GROW_MIN_FIELD_PCT.min(100) as u8,
            research_done: 0,
            research_total: 0,
            surveyed_zones: 0,
            surveyed_total: VICTORY_MIN_SURVEYED_ZONES,
            crystal_infused: false,
            life_core_tier: 0,
            life_core_tier_target: VICTORY_LIFE_CORE_TIER,
            high_rituals_done: 0,
            high_rituals_target: VICTORY_HIGH_RITUAL_COUNT,
            milestones_done: 0,
            milestones_total: VICTORY_MIN_MILESTONES.min(ALL_MILESTONE_EVENTS.len()),
            stable_run_ms: 0,
            stable_run_target_ms: STABLE_RUN_TARGET_MS,
            stable_run_done: false,
            warp_counter: 0,
            warp_warn_at: WARP_WARN_AT,
            warp_stop_at: WARP_STOP_AT,
            warp_can_start: true,
            warp_severity: MagicWarpSeverity::Normal,
            victory_latched: [false; 5],
            victory_completed: 0,
            victory_total: MAGIC_VICTORY_CRITERIA_COUNT,
            victory_settled: false,
            victory_settled_at_ms: None,
            victory_shown: false,
        }
    }
}

impl MagicHudState {
    /// 是否已同步到可供显示的魔法进度状态。
    pub fn active(&self) -> bool {
        self.synced
    }

    /// 当前区域谐场占比是否低于生长阈值。
    pub fn field_low(&self) -> bool {
        self.field_pct < self.field_low_threshold
    }

    /// 更新当前区域谐场占比（夹紧至 `0..=100`）。
    pub fn apply_field_pct(&mut self, pct: u8) {
        self.field_pct = pct.min(100);
        self.synced = true;
    }

    /// 从 `mw_mod_magic::WarpView` 同步失稳计数与告警等级。
    pub fn apply_warp_view(&mut self, view: &WarpView) {
        self.warp_counter = view.counter;
        self.warp_warn_at = view.warn_at;
        self.warp_stop_at = view.stop_at;
        self.warp_can_start = view.can_start;
        self.warp_severity = if !view.can_start || view.counter >= view.stop_at {
            MagicWarpSeverity::Stop
        } else if view.counter >= view.warn_at {
            MagicWarpSeverity::Warn
        } else {
            MagicWarpSeverity::Normal
        };
        self.synced = true;
    }

    /// 从 `mw_mod_magic::MilestoneTracker` 同步已达成里程碑计数。
    pub fn apply_milestones(&mut self, tracker: &MilestoneTracker) {
        self.milestones_done = tracker.count();
        self.milestones_total = ALL_MILESTONE_EVENTS.len();
        self.synced = true;
    }

    /// 从 `mw_mod_magic::StableRunTracker` 同步稳态运转进度。
    pub fn apply_stable_run(&mut self, tracker: &StableRunTracker) {
        self.stable_run_ms = tracker.run_ms();
        self.stable_run_target_ms = tracker.target_ms();
        self.stable_run_done = tracker.reached();
        self.synced = true;
    }

    /// 同步 `mw_mod_magic` 通关快照与聚合输入；首次满足通关且未弹出过结算时返回 `true`。
    pub fn apply_victory_snapshot(
        &mut self,
        snap: &MagicVictorySnapshot,
        input: &MagicVictoryInput,
    ) -> bool {
        self.research_done = input.core_research_done;
        self.research_total = input.core_research_total;
        self.surveyed_zones = input.surveyed_zones;
        self.crystal_infused = input.crystal_infused;
        self.life_core_tier = input.life_core_tier;
        self.high_rituals_done = input.high_rituals_done;
        self.milestones_done = input.milestones_done;
        self.stable_run_done |= input.stable_run_done;
        self.victory_latched = snap.latched;
        self.victory_completed = snap.completed_count;
        self.victory_total = snap.total_count;
        self.victory_settled = snap.settled;
        self.victory_settled_at_ms = snap.settled_at_ms;
        self.synced = true;
        self.should_show_victory_popup()
    }

    /// 是否应在当前帧首次弹出魔法通关结算浮层。
    pub fn should_show_victory_popup(&self) -> bool {
        self.victory_settled && !self.victory_shown
    }

    /// 标记魔法通关结算已展示（或用户已点击继续/返回标题）。
    pub fn mark_victory_shown(&mut self) {
        self.victory_shown = true;
    }

    /// 从存档标志预置 `victory_shown`，避免重开已通关存档重复弹窗。
    pub fn seed_victory_shown(&mut self, shown: bool) {
        self.victory_shown |= shown;
    }

    /// 取出一次待弹出的通关结算摘要并置位 `victory_shown`；已弹过或未通关返回 `None`。
    pub fn take_victory_popup(&mut self) -> Option<MagicVictorySummary> {
        if !self.should_show_victory_popup() {
            return None;
        }
        self.victory_shown = true;
        Some(MagicVictorySummary {
            settled_at_ms: self.victory_settled_at_ms.unwrap_or(0),
            completed_count: self.victory_completed,
            total_count: self.victory_total,
            research_done: self.research_done,
            research_total: self.research_total,
            milestones_done: self.milestones_done,
            milestones_total: self.milestones_total,
        })
    }
}

impl crate::game::VoxelGame {
    /// 只读访问魔法玩法包 HUD 状态。
    pub fn magic_hud(&self) -> &MagicHudState {
        &self.magic
    }

    /// 可变访问魔法玩法包 HUD 状态（供宿主同步通关弹窗标记）。
    pub fn magic_hud_mut(&mut self) -> &mut MagicHudState {
        &mut self.magic
    }

    /// 标记魔法通关结算已展示，避免重复弹出。
    pub fn mark_magic_victory_shown(&mut self) {
        self.magic.mark_victory_shown();
    }

    /// 从存档标志预置魔法 `victory_shown`。
    pub fn seed_magic_victory_shown(&mut self, shown: bool) {
        self.magic.seed_victory_shown(shown);
    }

    /// 取出首次魔法通关结算摘要并置位 `victory_shown`。
    pub fn take_magic_victory_popup(&mut self) -> Option<MagicVictorySummary> {
        self.magic.take_victory_popup()
    }
}
