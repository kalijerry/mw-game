//! 废城探险只读快照数据类型定义（对齐 `mw-expedition` 字段语义，零越界依赖）。

/// 配电支路优先级镜像（对应 `mw_expedition::power::PowerPriority`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExpeditionPowerPriority {
    /// 优先保障排水泵。
    #[default]
    PumpFirst,
    /// 优先保障货梯。
    LiftFirst,
}

/// 停工原因分类镜像（对应 `mw_expedition::report::StopReason`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

/// 单项工程单物品交付记录（对应 `OrderState::rows`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpeditionOrderItem {
    /// 物品键（不带命名空间前缀）。
    pub item: String,
    /// 已交件数。
    pub delivered: u32,
    /// 目标总数。
    pub total: u32,
}

impl ExpeditionOrderItem {
    /// 当前剩余缺口件数。
    pub fn gap(&self) -> u32 {
        self.total.saturating_sub(self.delivered)
    }
}

/// 单张工程单只读快照（对应 `mw_expedition::orders::OrderState`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionOrderSnapshot {
    /// 是否已完成。
    pub complete: bool,
    /// 修订号。
    pub revision: u64,
    /// 各项交付行。
    pub rows: Vec<ExpeditionOrderItem>,
    /// 贡献者数量。
    pub contributor_count: usize,
}

impl ExpeditionOrderSnapshot {
    /// 本单累计已交件数。
    pub fn delivered_total(&self) -> u32 {
        self.rows
            .iter()
            .fold(0u32, |acc, r| acc.saturating_add(r.delivered))
    }

    /// 本单当前剩余缺件总数。
    pub fn missing_total(&self) -> u32 {
        self.rows
            .iter()
            .fold(0u32, |acc, r| acc.saturating_add(r.gap()))
    }
}

/// 配电与排水只读快照（对应 `mw_expedition::power::{DrainageAccount, PowerAllocation}`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionPowerSnapshot {
    /// 主路是否得电。
    pub grid_powered: bool,
    /// 支路每秒供电上限（W）。
    pub capacity_w: u32,
    /// 当前配电优先级。
    pub priority: ExpeditionPowerPriority,
    /// 灯带是否得电。
    pub lamp_on: bool,
    /// 排水泵是否得电。
    pub pump_on: bool,
    /// 货梯是否得电。
    pub lift_on: bool,
    /// 排水泵缺电瓦数。
    pub pump_shortfall_w: u32,
    /// 货梯缺电瓦数。
    pub lift_shortfall_w: u32,
    /// 当前积水（毫升）。
    pub water_ml: u64,
    /// 检修道开通线水位（毫升）。
    pub dry_ml: u64,
    /// 累计已抽水量（毫升）。
    pub pumped_ml: u64,
    /// 排出端是否已满罐。
    pub tank_full: bool,
}

/// 持续服务与滤材补货只读快照（对应 `mw_expedition::service::StockSummary`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionServiceSnapshot {
    /// 可用实存份数。
    pub usable_on_hand: u32,
    /// 已预留份数。
    pub reserved: u32,
    /// 在制份数。
    pub in_production: u32,
    /// 在途份数。
    pub in_transit: u32,
    /// 已发起未接单份数。
    pub open_requested: u32,
    /// 相对目标的补货缺口。
    pub gap: u32,
    /// 是否因滤材耗尽停供。
    pub out_of_filter: bool,
    /// 连续达成的稳定服务周期数。
    pub stable_cycles: u32,
    /// 通关所需的连续稳定服务周期数。
    pub required_cycles: u32,
}

/// 返回报告只读摘要快照（对应 `mw_expedition::report::ReturnReportSummary`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionReportSnapshot {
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
    /// 窗口内批次事件总数。
    pub event_count: usize,
}

/// 整城竣工通关结算汇总（对应 `mw_expedition::victory::VictoryState`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionVictorySummary {
    /// 首次达成通关的游戏毫秒时刻。
    pub achieved_at_ms: u64,
    /// 三张工程单累计已交件数。
    pub delivered_total: u32,
    /// 累计已转走水量（毫升）。
    pub pumped_ml: u64,
    /// 达成的连续稳定服务周期数。
    pub stable_cycles: u32,
}

/// 单帧废城探险只读快照输入。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpeditionSnapshotInput {
    /// 主路复明工程单。
    pub lighting: ExpeditionOrderSnapshot,
    /// 排水复通工程单。
    pub drainage: ExpeditionOrderSnapshot,
    /// 货梯转运工程单。
    pub lift: ExpeditionOrderSnapshot,
    /// 配电与排水状态。
    pub power: ExpeditionPowerSnapshot,
    /// 持续服务与滤材补货状态。
    pub service: ExpeditionServiceSnapshot,
    /// 当前停工原因。
    pub current_stop: ExpeditionStopReason,
    /// 可选返回报告摘要。
    pub report: Option<ExpeditionReportSnapshot>,
    /// 是否已达成整城竣工通关。
    pub victory_achieved: bool,
    /// 首次达成通关的游戏毫秒时刻。
    pub achieved_at_ms: Option<u64>,
}
