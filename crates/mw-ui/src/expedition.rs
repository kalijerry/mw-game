//! 废城探险只读 HUD 模型、缺件标记、返回报告与通关结算摘要构建器。
//!
//! 本模块不依赖 `mw-expedition` 或任何世界/网络状态，只消费宿主传入的只读快照并输出
//! `DrawList`，通关结算复用 [`crate::VictoryOverlay`]（`VictoryTrack::Pack("expedition")`）。

mod draw;
#[cfg(test)]
mod tests;

pub use draw::{draw_return_report, draw_tracker_card};

use crate::mainline::format_clear_time;
use crate::victory_overlay::{VictoryStat, VictorySummary, VictoryTrack};

/// 废城探险通关路线键（对应 `VictoryTrack::Pack("expedition")`）。
pub const EXPEDITION_TRACK_ID: &str = "expedition";

/// 废城探险停工原因分类（只读展示镜像）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExpeditionStopReason {
    /// 正常运转或已竣工。
    #[default]
    None,
    /// 工程单备件尚未交齐。
    MissingParts,
    /// 主路无电。
    NoPower,
    /// 支路余量不足。
    PowerShortage,
    /// 排出端目的罐已满。
    TankFull,
    /// 滤材耗尽。
    OutOfFilter,
}

impl ExpeditionStopReason {
    /// 返回停工原因对应的本地化语言键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::None => "ui.expedition.stop.none",
            Self::MissingParts => "ui.expedition.stop.missing_parts",
            Self::NoPower => "ui.expedition.stop.no_power",
            Self::PowerShortage => "ui.expedition.stop.power_shortage",
            Self::TankFull => "ui.expedition.stop.tank_full",
            Self::OutOfFilter => "ui.expedition.stop.out_of_filter",
        }
    }
}

/// 废城探险配电支路优先级（只读展示镜像）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExpeditionPowerPriority {
    /// 优先保障排水泵。
    #[default]
    PumpFirst,
    /// 优先保障货梯。
    LiftFirst,
}

impl ExpeditionPowerPriority {
    /// 返回优先级对应的本地化语言键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::PumpFirst => "ui.expedition.power.pump_first",
            Self::LiftFirst => "ui.expedition.power.lift_first",
        }
    }
}

/// 工程单中的单个物品交付行（只读）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpeditionOrderRow {
    /// 物品键或已本地化名称。
    pub item: String,
    /// 已交件数。
    pub delivered: u32,
    /// 目标总数。
    pub total: u32,
}

impl ExpeditionOrderRow {
    /// 当前剩余缺口件数。
    pub fn gap(&self) -> u32 {
        self.total.saturating_sub(self.delivered)
    }
}

/// 单张工程单的只读进度摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionOrderView {
    /// 工程单标题语言键。
    pub title_key: &'static str,
    /// 是否已完成。
    pub complete: bool,
    /// 各项交付进度行。
    pub rows: Vec<ExpeditionOrderRow>,
}

/// 返回报告只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionReturnReportView {
    /// 报告起点（游戏毫秒）。
    pub from_ms: u64,
    /// 报告终点（游戏毫秒）。
    pub to_ms: u64,
    /// 窗口内耗时最长的停工原因。
    pub longest_stop: ExpeditionStopReason,
    /// 最长停工持续毫秒数。
    pub longest_stop_ms: u64,
    /// 累计已交件数。
    pub delivered_total: u32,
    /// 当前在途份数。
    pub in_transit: u32,
    /// 当前尚缺份数。
    pub shortfall: u32,
}

/// 废城探险任务追踪 HUD 只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionHudView {
    /// 主路复明工程单。
    pub lighting: ExpeditionOrderView,
    /// 排水复通工程单。
    pub drainage: ExpeditionOrderView,
    /// 货梯转运工程单。
    pub lift: ExpeditionOrderView,
    /// 主路是否供电。
    pub grid_powered: bool,
    /// 当前支路优先级。
    pub priority: ExpeditionPowerPriority,
    /// 排水泵因功率不足产生的缺口瓦数。
    pub pump_shortfall_w: u32,
    /// 货梯因功率不足产生的缺口瓦数。
    pub lift_shortfall_w: u32,
    /// 当前积水（毫升）。
    pub water_ml: u64,
    /// 检修道开通水位（毫升）。
    pub dry_ml: u64,
    /// 累计已抽水量（毫升）。
    pub pumped_ml: u64,
    /// 可用滤材实存份数。
    pub usable_filters: u32,
    /// 在途滤材份数。
    pub in_transit_filters: u32,
    /// 滤材补货缺口份数。
    pub filter_gap: u32,
    /// 连续达成的稳定服务周期数。
    pub stable_service_cycles: u32,
    /// 达成通关所需的稳定服务周期数。
    pub required_service_cycles: u32,
    /// 当前停工原因。
    pub current_stop: ExpeditionStopReason,
    /// 可选返回报告只读摘要。
    pub report: Option<ExpeditionReturnReportView>,
    /// 是否已达成整城竣工通关。
    pub victory_achieved: bool,
    /// 首次通关游戏毫秒时刻。
    pub achieved_at_ms: Option<u64>,
    /// 是否处于收起态。
    pub collapsed: bool,
}

/// 构建供 [`crate::VictoryOverlay`] 使用的废城探险通关结算摘要。
pub fn build_expedition_victory_summary(
    clear_ms: u64,
    delivered_total: u32,
    pumped_ml: u64,
    stable_cycles: u32,
) -> VictorySummary {
    let pumped_l = pumped_ml / 1000;
    VictorySummary {
        track: VictoryTrack::Pack(EXPEDITION_TRACK_ID),
        title: crate::i18n::tr("ui.expedition.victory_title"),
        summary: crate::i18n::tr("ui.expedition.victory_summary"),
        stats: vec![
            VictoryStat {
                label: crate::i18n::tr("ui.expedition.stat_clear_time"),
                value: format_clear_time(clear_ms),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.expedition.stat_delivered"),
                value: delivered_total.to_string(),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.expedition.stat_pumped"),
                value: format!("{pumped_l} L"),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.expedition.stat_service_cycles"),
                value: stable_cycles.to_string(),
            },
        ],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
