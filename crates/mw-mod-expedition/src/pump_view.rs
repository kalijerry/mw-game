//! 泵站只读视图及世界请求/库存特征实现。

use crate::pump::{Pump, PumpState};
use mw_expedition::power::{PowerAllocation, PowerPriority};
use mw_expedition::report::{ReportLog, StopReason};
use mw_expedition::service::StockSummary;
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use std::collections::BTreeMap;

/// 泵站的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PumpView {
    /// 排水工程单各项（物品键、已交、总数）。
    pub rows: Vec<(&'static str, u32, u32)>,
    /// 当前积水，升。
    pub water_l: u64,
    /// 所处步骤。
    pub state: PumpState,
    /// 当前配电优先级。
    pub priority: PowerPriority,
    /// 当前配电分配结果。
    pub allocation: PowerAllocation,
    /// 货梯工程单各项（物品键、已交、总数）。
    pub lift_rows: Vec<(&'static str, u32, u32)>,
    /// 货梯工程单是否已竣工。
    pub lift_done: bool,
    /// 排水工程单贡献者统计。
    pub drainage_contributions: BTreeMap<u64, u32>,
    /// 货梯工程单贡献者统计。
    pub lift_contributions: BTreeMap<u64, u32>,
    /// 是否曾观测到主路供电亮灯。
    pub lighting_confirmed: bool,
    /// 滤材补货对账摘要。
    pub stock_summary: StockSummary,
    /// 当前滤材剩余可处理水量（毫升）。
    pub filter_remaining_ml: u64,
    /// 累计已处理工业用水（毫升）。
    pub service_processed_ml: u64,
    /// 是否因滤材耗尽停供。
    pub out_of_filter: bool,
    /// 连续达成的稳定服务周期数。
    pub stable_cycles: u32,
    /// 当前停工原因。
    pub stop_reason: StopReason,
    /// 灯带累计耗能（整数）。
    pub lamp_energy: u64,
    /// 排水泵累计耗能（整数）。
    pub pump_energy: u64,
    /// 货梯累计耗能（整数）。
    pub lift_energy: u64,
    /// 是否已达成整城竣工通关。
    pub victory_achieved: bool,
    /// 首次达成竣工通关的游戏毫秒时刻。
    pub victory_at_ms: Option<u64>,
    /// 返回报告只读日志。
    pub report: ReportLog,
    requests: Vec<WorldRequest>,
}

impl PumpView {
    pub(crate) fn from_pump(p: &Pump) -> Self {
        Self {
            rows: p.drainage_order.rows().collect(),
            water_l: p.drainage.water_ml / 1000,
            state: p.state(),
            priority: p.drainage.priority,
            allocation: p.drainage.allocation(),
            lift_rows: p.lift_order.rows().collect(),
            lift_done: p.lift_order.complete(),
            drainage_contributions: p.drainage_order.contributions().clone(),
            lift_contributions: p.lift_order.contributions().clone(),
            lighting_confirmed: p.lighting_confirmed,
            stock_summary: p.service.summary(),
            filter_remaining_ml: p.service.current_filter_remaining_ml(),
            service_processed_ml: p.service.total_processed_ml(),
            out_of_filter: p.service.out_of_filter(),
            stable_cycles: p.service.stable_cycles(),
            stop_reason: p.compute_stop_reason(),
            lamp_energy: p.drainage.lamp_energy(),
            pump_energy: p.drainage.pump_energy(),
            lift_energy: p.drainage.lift_energy(),
            victory_achieved: p.victory.achieved(),
            victory_at_ms: p.victory.achieved_at_ms(),
            report: p.report.clone(),
            requests: p.outbox.pending().to_vec(),
        }
    }
}

impl WorldRequests for PumpView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for PumpView {
    fn stock(&self) -> Vec<(String, u64)> {
        let s = self.stock_summary;
        if s.on_hand == 0 {
            Vec::new()
        } else {
            vec![(
                mw_expedition::service::FILTER_ITEM.to_owned(),
                u64::from(s.on_hand),
            )]
        }
    }
    fn accepts(&self, item: &str) -> u64 {
        self.rows
            .iter()
            .find(|r| r.0 == item)
            .map_or(0, |r| u64::from(r.2 - r.1))
    }
}
