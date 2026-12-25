//! 持续服务补货订单流转、去重、窗口统计与读档还原。

use crate::service::{
    FilterService, OrderStatus, ReplenishOrder, MAX_ACTIVE_ORDERS, MAX_SETTLED_ORDERS,
    SERVICE_REORDER_BELOW, SERVICE_WINDOW_MS, WATER_PER_FILTER_ML,
};
use std::collections::BTreeSet;

impl FilterService {
    /// 尝试发起补货请求：仅当可用实存低于 `2` 且仍有未被活跃订单覆盖的缺口时开单。
    /// 重复刷新与双终端同时调用均不会重开第二单。
    pub fn request_replenish(&mut self, at_ms: u64, terminal_id: u64) -> Option<ReplenishOrder> {
        let s = self.summary();
        if s.usable >= SERVICE_REORDER_BELOW || s.gap == 0 {
            return None;
        }
        let id = self.next_order_id;
        self.next_order_id = self.next_order_id.saturating_add(1);
        let order = ReplenishOrder {
            id,
            qty: s.gap,
            opened_at_ms: at_ms,
            terminal_id,
            state: OrderStatus::Open,
        };
        self.active_orders.push(order.clone());
        Some(order)
    }

    /// 接单进入在制阶段（幂等保护）。
    pub fn accept_order(&mut self, order_id: u64) -> Result<(), &'static str> {
        let order = self
            .active_orders
            .iter_mut()
            .find(|o| o.id == order_id)
            .ok_or("找不到补货单")?;
        if order.state != OrderStatus::Open {
            return Err("补货单状态不可接单");
        }
        order.state = OrderStatus::Accepted;
        self.in_production = self.in_production.saturating_add(order.qty);
        Ok(())
    }

    /// 发货进入在途阶段。
    pub fn ship_order(&mut self, order_id: u64) -> Result<(), &'static str> {
        let order = self
            .active_orders
            .iter_mut()
            .find(|o| o.id == order_id)
            .ok_or("找不到补货单")?;
        if order.state != OrderStatus::Accepted {
            return Err("补货单状态不可发货");
        }
        order.state = OrderStatus::Shipped;
        self.in_production = self.in_production.saturating_sub(order.qty);
        self.in_transit = self.in_transit.saturating_add(order.qty);
        Ok(())
    }

    /// 到货签收（含迟到/重复回执去重）：同一订单或同一回执号只会入仓一次。
    pub fn arrive_order(&mut self, order_id: u64, receipt_id: u64) -> Result<bool, &'static str> {
        if self.settled_orders.contains(&order_id) || self.handled_receipts.contains(&receipt_id) {
            return Ok(false);
        }
        let pos = self
            .active_orders
            .iter()
            .position(|o| o.id == order_id)
            .ok_or("找不到补货单")?;
        if self.active_orders[pos].state != OrderStatus::Shipped {
            return Err("补货单尚未在途");
        }
        let order = self.active_orders.remove(pos);
        self.in_transit = self.in_transit.saturating_sub(order.qty);
        self.on_hand = self.on_hand.saturating_add(order.qty);
        if self.usable_on_hand() > 0 {
            self.out_of_filter = false;
        }
        remember_id(&mut self.settled_orders, order_id);
        remember_id(&mut self.handled_receipts, receipt_id);
        Ok(true)
    }

    /// 撤销尚未开工的补货单；已开工或在途订单拒绝直接撤单。
    pub fn cancel_order(&mut self, order_id: u64) -> Result<u32, &'static str> {
        let pos = self
            .active_orders
            .iter()
            .position(|o| o.id == order_id)
            .ok_or("找不到补货单")?;
        if self.active_orders[pos].state != OrderStatus::Open {
            return Err("已开工或在途订单不可直接撤单");
        }
        let order = self.active_orders.remove(pos);
        remember_id(&mut self.settled_orders, order_id);
        Ok(order.qty)
    }

    /// 按 60 秒窗口推进持续服务稳定性计数；返回窗口是否刚达成新周期。
    pub fn advance_window(&mut self, now_ms: u64, min_processed_ml: u64) -> bool {
        let Some(start) = self.window_start_ms else {
            self.window_start_ms = Some(now_ms);
            return false;
        };
        if now_ms < start.saturating_add(SERVICE_WINDOW_MS) {
            return false;
        }
        let ok = !self.window_faulted
            && !self.out_of_filter
            && self.window_processed_ml >= min_processed_ml;
        if ok {
            self.stable_cycles = self.stable_cycles.saturating_add(1);
        } else {
            self.stable_cycles = 0;
        }
        self.window_start_ms = Some(now_ms);
        self.window_faulted = false;
        self.window_processed_ml = 0;
        ok
    }

    /// 读档还原并校验不变量。
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        on_hand: u32,
        reserved: u32,
        in_production: u32,
        in_transit: u32,
        current_filter_remaining_ml: u64,
        total_processed_ml: u64,
        next_order_id: u64,
        active_orders: Vec<ReplenishOrder>,
        settled_orders: BTreeSet<u64>,
        handled_receipts: BTreeSet<u64>,
        out_of_filter: bool,
        stable_cycles: u32,
        window_start_ms: Option<u64>,
        window_faulted: bool,
        window_processed_ml: u64,
    ) -> Result<Self, &'static str> {
        if reserved > on_hand {
            return Err("服务仓预留量超出实存");
        }
        if current_filter_remaining_ml > WATER_PER_FILTER_ML {
            return Err("当前滤材余量超出上限");
        }
        if next_order_id == 0 {
            return Err("补货单起始编号无效");
        }
        if active_orders.len() > MAX_ACTIVE_ORDERS {
            return Err("活跃补货单数量超出上限");
        }
        if settled_orders.len() > MAX_SETTLED_ORDERS || handled_receipts.len() > MAX_SETTLED_ORDERS
        {
            return Err("已结算订单或回执数量超出上限");
        }
        Ok(Self {
            on_hand,
            reserved,
            in_production,
            in_transit,
            current_filter_remaining_ml,
            total_processed_ml,
            next_order_id,
            active_orders,
            settled_orders,
            handled_receipts,
            out_of_filter,
            stable_cycles,
            window_start_ms,
            window_faulted,
            window_processed_ml,
        })
    }
}

fn remember_id(set: &mut BTreeSet<u64>, id: u64) {
    if set.len() >= MAX_SETTLED_ORDERS {
        if let Some(oldest) = set.iter().next().copied() {
            set.remove(&oldest);
        }
    }
    set.insert(id);
}
