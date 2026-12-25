//! 废城探险只读 HUD 进度快照汇总（对齐 `mw-expedition` 字段语义，零越界依赖）。
//!
//! 本模块不依赖 `mw-expedition` 或任何可选玩法包，关闭全部可选特性时仍可编译；
//! 仅保存宿主同步来的只读工程单、配电支路、持续服务、返回报告与整城竣工状态。

mod types;

pub use types::{
    ExpeditionOrderItem, ExpeditionOrderSnapshot, ExpeditionPowerPriority, ExpeditionPowerSnapshot,
    ExpeditionReportSnapshot, ExpeditionServiceSnapshot, ExpeditionSnapshotInput,
    ExpeditionStopReason, ExpeditionVictorySummary,
};

use crate::game::VoxelGame;

/// 客户端持有的只读废城探险 HUD 状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionHudState {
    /// 是否已收到至少一份探险快照。
    pub synced: bool,
    /// 最近一份只读快照。
    pub snapshot: ExpeditionSnapshotInput,
    /// 本存档是否已弹出过废城通关结算浮层（防止重复弹窗）。
    pub victory_shown: bool,
    /// 追踪卡是否处于收起状态。
    pub collapsed: bool,
}

impl ExpeditionHudState {
    /// 应用一份权威只读快照；首次观察到 `victory_achieved && !victory_shown` 时返回 `true`。
    pub fn apply_snapshot(&mut self, snap: ExpeditionSnapshotInput) -> bool {
        self.snapshot = snap;
        self.synced = true;
        self.should_show_victory_popup()
    }

    /// 是否存在可供渲染的探险进度。
    pub fn active(&self) -> bool {
        self.synced
    }

    /// 是否应在当前帧首次弹出废城通关结算浮层。
    pub fn should_show_victory_popup(&self) -> bool {
        self.snapshot.victory_achieved && !self.victory_shown
    }

    /// 标记废城通关结算已弹出或已确认继续/返回标题。
    pub fn mark_victory_shown(&mut self) {
        self.victory_shown = true;
    }

    /// 从本地存档标记预置 `victory_shown`。
    pub fn seed_victory_shown(&mut self, shown: bool) {
        self.victory_shown |= shown;
    }

    /// 累计已交件数（三张工程单合计）。
    pub fn delivered_total(&self) -> u32 {
        self.snapshot
            .lighting
            .delivered_total()
            .saturating_add(self.snapshot.drainage.delivered_total())
            .saturating_add(self.snapshot.lift.delivered_total())
    }

    /// 剩余缺件总数（三张工程单合计）。
    pub fn total_missing_parts(&self) -> u32 {
        self.snapshot
            .lighting
            .missing_total()
            .saturating_add(self.snapshot.drainage.missing_total())
            .saturating_add(self.snapshot.lift.missing_total())
    }

    /// 取出一次待弹出的废城通关结算汇总并置位 `victory_shown`。
    pub fn take_victory_popup(&mut self) -> Option<ExpeditionVictorySummary> {
        if !self.should_show_victory_popup() {
            return None;
        }
        self.victory_shown = true;
        Some(ExpeditionVictorySummary {
            achieved_at_ms: self.snapshot.achieved_at_ms.unwrap_or(0),
            delivered_total: self.delivered_total(),
            pumped_ml: self.snapshot.power.pumped_ml,
            stable_cycles: self.snapshot.service.stable_cycles,
        })
    }

    /// 设置追踪卡收起状态。
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }

    /// 切换追踪卡收起状态并返回新值。
    pub fn toggle_collapsed(&mut self) -> bool {
        self.collapsed = !self.collapsed;
        self.collapsed
    }
}

impl VoxelGame {
    /// 应用一份只读废城探险进度快照。
    pub fn apply_expedition_snapshot(&mut self, snap: ExpeditionSnapshotInput) -> bool {
        self.expedition.apply_snapshot(snap)
    }

    /// 只读访问废城探险 HUD 状态。
    pub fn expedition_hud(&self) -> &ExpeditionHudState {
        &self.expedition
    }

    /// 标记废城通关结算已展示，避免重复弹出。
    pub fn mark_expedition_victory_shown(&mut self) {
        self.expedition.mark_victory_shown();
    }

    /// 从存档标志预置废城 `victory_shown`。
    pub fn seed_expedition_victory_shown(&mut self, shown: bool) {
        self.expedition.seed_victory_shown(shown);
    }

    /// 取出首次废城通关结算汇总并置位 `victory_shown`。
    pub fn take_expedition_victory_popup(&mut self) -> Option<ExpeditionVictorySummary> {
        self.expedition.take_victory_popup()
    }
}

#[cfg(test)]
mod tests;
