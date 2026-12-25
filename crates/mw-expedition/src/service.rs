//! 持续服务与滤材补货状态机（订单去重、库存互斥、599L/600L/到货边界）。
//!
//! 对应提案第五节例二：
//! - 每处理 `600_000` 毫升（600 升）工业用水消耗 `1` 份滤材。
//! - 服务仓目标 `6` 份，可用实存低于 `2` 份时才发起补货请求。
//! - 实存、预留、在制、在途严格互斥；补货缺口 = 目标 - (可用实存 + 在制 + 在途 + 未接单需求)。
//! - 重复刷新、迟到回执与双终端同时打开都不会重开第二张重复订单。

use std::collections::BTreeSet;

/// 滤材物品键（不带命名空间前缀）。
pub const FILTER_ITEM: &str = "filter_media";
/// 每份滤材可处理的水量（毫升，即 600 升）。
pub const WATER_PER_FILTER_ML: u64 = 600_000;
/// 服务仓目标份数。
pub const SERVICE_TARGET_FILTERS: u32 = 6;
/// 可用实存低于该值时触发补货。
pub const SERVICE_REORDER_BELOW: u32 = 2;
/// 稳定服务判定窗口长度（游戏毫秒，即 60 秒）。
pub const SERVICE_WINDOW_MS: u64 = 60_000;
/// 达成整城通关所需的连续稳定服务周期数。
pub const STABLE_SERVICE_CYCLES: u32 = 3;
/// 最多记录的已结算订单号数量。
pub const MAX_SETTLED_ORDERS: usize = 256;
/// 最多同时保留的活跃补货订单数量。
pub const MAX_ACTIVE_ORDERS: usize = 64;

/// 补货订单生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderStatus {
    /// 已发起请求，尚未开工（可撤单释放缺口）。
    Open,
    /// 已接单在制（不可直接撤单）。
    Accepted,
    /// 已发运在途（到货按原归属入仓）。
    Shipped,
    /// 已到货结算。
    Arrived,
    /// 已在开工前撤单。
    Cancelled,
}

/// 一张滤材补货订单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplenishOrder {
    /// 订单唯一编号（单调递增）。
    pub id: u64,
    /// 订购份数。
    pub qty: u32,
    /// 下单游戏毫秒时刻。
    pub opened_at_ms: u64,
    /// 发起终端编号。
    pub terminal_id: u64,
    /// 当前状态。
    pub state: OrderStatus,
}

/// 服务仓补货对账摘要（只读）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockSummary {
    /// 目标份数。
    pub target: u32,
    /// 物理实存份数。
    pub on_hand: u32,
    /// 实存中已被占用的预留份数。
    pub reserved: u32,
    /// 当前可用于服务的实存（`on_hand - reserved`）。
    pub usable: u32,
    /// 已接单在制但未发运份数。
    pub in_production: u32,
    /// 已发运在途份数。
    pub in_transit: u32,
    /// 已发起但尚未接单的请求份数。
    pub open_requested: u32,
    /// 已落实份数（`usable + in_production + in_transit`）。
    pub committed: u32,
    /// 相对目标仍需新订购的缺口份数。
    pub gap: u32,
}

/// 持续供水与滤材补货服务状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterService {
    pub(crate) on_hand: u32,
    pub(crate) reserved: u32,
    pub(crate) in_production: u32,
    pub(crate) in_transit: u32,
    pub(crate) current_filter_remaining_ml: u64,
    pub(crate) total_processed_ml: u64,
    pub(crate) next_order_id: u64,
    pub(crate) active_orders: Vec<ReplenishOrder>,
    pub(crate) settled_orders: BTreeSet<u64>,
    pub(crate) handled_receipts: BTreeSet<u64>,
    pub(crate) out_of_filter: bool,
    pub(crate) stable_cycles: u32,
    pub(crate) window_start_ms: Option<u64>,
    pub(crate) window_faulted: bool,
    pub(crate) window_processed_ml: u64,
}

impl Default for FilterService {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterService {
    /// 创建空库存服务状态。
    pub fn new() -> Self {
        Self {
            on_hand: 0,
            reserved: 0,
            in_production: 0,
            in_transit: 0,
            current_filter_remaining_ml: 0,
            total_processed_ml: 0,
            next_order_id: 1,
            active_orders: Vec::new(),
            settled_orders: BTreeSet::new(),
            handled_receipts: BTreeSet::new(),
            out_of_filter: false,
            stable_cycles: 0,
            window_start_ms: None,
            window_faulted: false,
            window_processed_ml: 0,
        }
    }

    /// 构造带初始库存的状态（用于独立算例与测试）。
    pub fn with_stock(
        on_hand: u32,
        reserved: u32,
        in_production: u32,
        in_transit: u32,
    ) -> Result<Self, &'static str> {
        if reserved > on_hand {
            return Err("预留量超出实存");
        }
        let mut s = Self::new();
        s.on_hand = on_hand;
        s.reserved = reserved;
        s.in_production = in_production;
        s.in_transit = in_transit;
        Ok(s)
    }

    /// 可用实存。
    pub fn usable_on_hand(&self) -> u32 {
        self.on_hand.saturating_sub(self.reserved)
    }
    /// 物理实存。
    pub fn on_hand(&self) -> u32 {
        self.on_hand
    }
    /// 已预留份数。
    pub fn reserved(&self) -> u32 {
        self.reserved
    }
    /// 在制份数。
    pub fn in_production(&self) -> u32 {
        self.in_production
    }
    /// 在途份数。
    pub fn in_transit(&self) -> u32 {
        self.in_transit
    }
    /// 当前已装填滤材的剩余可处理水量（毫升，`0..=600_000`）。
    pub fn current_filter_remaining_ml(&self) -> u64 {
        self.current_filter_remaining_ml
    }
    /// 累计已处理水量（毫升）。
    pub fn total_processed_ml(&self) -> u64 {
        self.total_processed_ml
    }
    /// 是否因滤材耗尽停供。
    pub fn out_of_filter(&self) -> bool {
        self.out_of_filter
    }
    /// 连续达成的稳定服务周期数。
    pub fn stable_cycles(&self) -> u32 {
        self.stable_cycles
    }
    /// 活跃订单列表（只读）。
    pub fn active_orders(&self) -> &[ReplenishOrder] {
        &self.active_orders
    }
    /// 已结算订单号集合（只读）。
    pub fn settled_orders(&self) -> &BTreeSet<u64> {
        &self.settled_orders
    }
    /// 已处理回执号集合（只读）。
    pub fn handled_receipts(&self) -> &BTreeSet<u64> {
        &self.handled_receipts
    }
    /// 下一订单编号。
    pub fn next_order_id(&self) -> u64 {
        self.next_order_id
    }
    /// 当前服务窗口开始时刻。
    pub fn window_start_ms(&self) -> Option<u64> {
        self.window_start_ms
    }
    /// 当前窗口是否发生故障停供。
    pub fn window_faulted(&self) -> bool {
        self.window_faulted
    }
    /// 当前窗口累计处理量。
    pub fn window_processed_ml(&self) -> u64 {
        self.window_processed_ml
    }

    /// 生成只读库存对账摘要。
    pub fn summary(&self) -> StockSummary {
        let usable = self.usable_on_hand();
        let committed = usable
            .saturating_add(self.in_production)
            .saturating_add(self.in_transit);
        let open_requested: u32 = self
            .active_orders
            .iter()
            .filter(|o| o.state == OrderStatus::Open)
            .map(|o| o.qty)
            .sum();
        let gap = SERVICE_TARGET_FILTERS
            .saturating_sub(committed)
            .saturating_sub(open_requested);
        StockSummary {
            target: SERVICE_TARGET_FILTERS,
            on_hand: self.on_hand,
            reserved: self.reserved,
            usable,
            in_production: self.in_production,
            in_transit: self.in_transit,
            open_requested,
            committed,
            gap,
        }
    }

    /// 实存到货（非补货单绑定直接入仓），恢复供水标志。
    pub fn receive_direct(&mut self, qty: u32) {
        self.on_hand = self.on_hand.saturating_add(qty);
        if qty > 0 && self.usable_on_hand() > 0 {
            self.out_of_filter = false;
        }
    }

    /// 预留一部分实存；不得超出物理实存。
    pub fn set_reserved(&mut self, reserved: u32) -> Result<(), &'static str> {
        if reserved > self.on_hand {
            return Err("预留量超出实存");
        }
        self.reserved = reserved;
        Ok(())
    }

    /// 处理最多 `requested_ml` 毫升工业用水，返回实际处理量。
    /// 滤材仅在真正消耗时扣减，保留 `current_filter_remaining_ml` 以跨存读档。
    pub fn process_water(&mut self, requested_ml: u64) -> u64 {
        let mut left = requested_ml;
        let mut done = 0u64;
        while left > 0 {
            if self.current_filter_remaining_ml == 0 {
                if self.usable_on_hand() > 0 {
                    self.on_hand -= 1;
                    self.current_filter_remaining_ml = WATER_PER_FILTER_ML;
                } else {
                    self.out_of_filter = true;
                    self.window_faulted = true;
                    break;
                }
            }
            let step = left.min(self.current_filter_remaining_ml);
            self.current_filter_remaining_ml -= step;
            left -= step;
            done = done.saturating_add(step);
        }
        self.total_processed_ml = self.total_processed_ml.saturating_add(done);
        self.window_processed_ml = self.window_processed_ml.saturating_add(done);
        if self.current_filter_remaining_ml == 0 && self.usable_on_hand() == 0 {
            self.out_of_filter = true;
        } else if done > 0 {
            self.out_of_filter = false;
        }
        done
    }
}
