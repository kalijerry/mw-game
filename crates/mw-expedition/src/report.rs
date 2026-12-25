//! 返回报告所需的只读摘要：停工原因与批次变化事件流。
//!
//! 多名玩家可各自传入出发时刻读取报告，读取过程严格只读（`&self`），不改变任何模拟状态。

use std::collections::BTreeMap;

/// 站点事件日志容量上限（防止存档无限增长）。
pub const MAX_REPORT_EVENTS: usize = 64;

/// 停工原因分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum StopReason {
    /// 正常运转或已竣工。
    #[default]
    None,
    /// 工程单备件尚未交齐。
    MissingParts,
    /// 主路无电。
    NoPower,
    /// 支路余量不足（被优先级抢占）。
    PowerShortage,
    /// 排出端目的罐已满。
    TankFull,
    /// 滤材耗尽。
    OutOfFilter,
}

/// 批次与运行变化事件类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchEventKind {
    /// 工程单收到有效交料。
    Delivered,
    /// 发起补货订单。
    OrderOpened,
    /// 补货订单已接单在制。
    OrderAccepted,
    /// 补货订单已发货在途。
    OrderShipped,
    /// 补货订单已到货入仓。
    OrderArrived,
    /// 补货订单在开工前撤单。
    OrderCancelled,
    /// 进入停工状态。
    Paused,
    /// 从停工恢复运行。
    Resumed,
    /// 切换配电优先级。
    PriorityChanged,
    /// 达成整城竣工通关。
    VictoryReached,
}

/// 单条批次变化事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchEvent {
    /// 事件发生的游戏毫秒时刻。
    pub at_ms: u64,
    /// 事件类型。
    pub kind: BatchEventKind,
    /// 操作者 ID（`0` 表示系统自动触发）。
    pub actor: u64,
    /// 关联数量（交料件数、订购份数或当前优先级码）。
    pub qty: u32,
    /// 关联停工原因。
    pub reason: StopReason,
}

/// 按时间窗口提取的返回报告只读摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnReportSummary {
    /// 报告起点（游戏毫秒）。
    pub from_ms: u64,
    /// 报告终点（游戏毫秒）。
    pub to_ms: u64,
    /// 窗口内耗时最长的停工原因。
    pub longest_stop: StopReason,
    /// 最长停工持续毫秒数。
    pub longest_stop_ms: u64,
    /// 窗口内按时间顺序排列的批次变化事件。
    pub events: Vec<BatchEvent>,
    /// 累计已交件数。
    pub delivered_total: u32,
    /// 当前在途份数。
    pub in_transit: u32,
    /// 当前尚缺份数。
    pub shortfall: u32,
}

/// 停工原因与批次变化记录器。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ReportLog {
    current_stop: StopReason,
    current_stop_since_ms: Option<u64>,
    events: Vec<BatchEvent>,
}

impl ReportLog {
    /// 创建空日志。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前停工原因。
    pub fn current_stop(&self) -> StopReason {
        self.current_stop
    }

    /// 当前停工开始时刻。
    pub fn current_stop_since_ms(&self) -> Option<u64> {
        self.current_stop_since_ms
    }

    /// 已记录的事件（只读）。
    pub fn events(&self) -> &[BatchEvent] {
        &self.events
    }

    /// 记录一条事件；超出容量时淘汰最旧的一条。
    pub fn push(&mut self, event: BatchEvent) {
        if self.events.len() >= MAX_REPORT_EVENTS {
            self.events.remove(0);
        }
        self.events.push(event);
    }

    /// 更新当前停工原因；状态变化时自动追加 `Paused` 或 `Resumed` 事件。
    pub fn set_stop(&mut self, reason: StopReason, at_ms: u64) {
        if reason == self.current_stop {
            return;
        }
        self.current_stop = reason;
        if reason == StopReason::None {
            self.current_stop_since_ms = None;
            self.push(BatchEvent {
                at_ms,
                kind: BatchEventKind::Resumed,
                actor: 0,
                qty: 0,
                reason: StopReason::None,
            });
        } else {
            self.current_stop_since_ms = Some(at_ms);
            self.push(BatchEvent {
                at_ms,
                kind: BatchEventKind::Paused,
                actor: 0,
                qty: 0,
                reason,
            });
        }
    }

    /// 提取 `[from_ms, to_ms]` 区间内的只读摘要（不改变任何状态）。
    pub fn summary(
        &self,
        from_ms: u64,
        to_ms: u64,
        delivered_total: u32,
        in_transit: u32,
        shortfall: u32,
    ) -> ReturnReportSummary {
        let mut durations: BTreeMap<StopReason, u64> = BTreeMap::new();
        let mut active: Option<(StopReason, u64)> = None;
        let mut filtered = Vec::new();

        for &ev in &self.events {
            if matches!(ev.kind, BatchEventKind::Paused | BatchEventKind::Resumed) {
                if let Some((prev, start)) = active.take() {
                    let s = start.max(from_ms);
                    let e = ev.at_ms.min(to_ms);
                    if e > s && prev != StopReason::None {
                        *durations.entry(prev).or_insert(0) += e - s;
                    }
                }
                if ev.kind == BatchEventKind::Paused && ev.reason != StopReason::None {
                    active = Some((ev.reason, ev.at_ms));
                }
            }
            if ev.at_ms >= from_ms && ev.at_ms <= to_ms {
                filtered.push(ev);
            }
        }
        if let Some((prev, start)) = active {
            let s = start.max(from_ms);
            if to_ms > s && prev != StopReason::None {
                *durations.entry(prev).or_insert(0) += to_ms - s;
            }
        }

        let (longest_stop, longest_stop_ms) = durations
            .into_iter()
            .max_by_key(|&(reason, ms)| (ms, reason))
            .unwrap_or((StopReason::None, 0));

        ReturnReportSummary {
            from_ms,
            to_ms,
            longest_stop,
            longest_stop_ms,
            events: filtered,
            delivered_total,
            in_transit,
            shortfall,
        }
    }

    /// 读档恢复。
    pub fn restore(
        current_stop: StopReason,
        current_stop_since_ms: Option<u64>,
        events: Vec<BatchEvent>,
    ) -> Result<Self, &'static str> {
        if events.len() > MAX_REPORT_EVENTS {
            return Err("报告事件数量超出上限");
        }
        Ok(Self {
            current_stop,
            current_stop_since_ms,
            events,
        })
    }
}
