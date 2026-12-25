//! 滤材补货服务、返回报告、配电优先级与通关状态的二进制编解码。

use crate::codec::{
    bounded_len, byte, flag, number, opt_u64, put_opt_u64, put_u64, put_u64_set, u64_le, u64_set,
};
use mw_expedition::power::PowerPriority;
use mw_expedition::report::{BatchEvent, BatchEventKind, ReportLog, StopReason, MAX_REPORT_EVENTS};
use mw_expedition::service::{
    FilterService, OrderStatus, ReplenishOrder, MAX_ACTIVE_ORDERS, MAX_SETTLED_ORDERS,
};
use mw_expedition::victory::VictoryState;

pub(crate) fn put_priority(out: &mut Vec<u8>, p: PowerPriority) {
    out.push(match p {
        PowerPriority::PumpFirst => 0,
        PowerPriority::LiftFirst => 1,
    });
}

pub(crate) fn priority(b: &mut &[u8]) -> Result<PowerPriority, String> {
    match byte(b)? {
        0 => Ok(PowerPriority::PumpFirst),
        1 => Ok(PowerPriority::LiftFirst),
        _ => Err("配电优先级无效".into()),
    }
}

fn put_stop(out: &mut Vec<u8>, r: StopReason) {
    out.push(match r {
        StopReason::None => 0,
        StopReason::MissingParts => 1,
        StopReason::NoPower => 2,
        StopReason::PowerShortage => 3,
        StopReason::TankFull => 4,
        StopReason::OutOfFilter => 5,
    });
}

fn stop(b: &mut &[u8]) -> Result<StopReason, String> {
    match byte(b)? {
        0 => Ok(StopReason::None),
        1 => Ok(StopReason::MissingParts),
        2 => Ok(StopReason::NoPower),
        3 => Ok(StopReason::PowerShortage),
        4 => Ok(StopReason::TankFull),
        5 => Ok(StopReason::OutOfFilter),
        _ => Err("停工原因无效".into()),
    }
}

fn put_event_kind(out: &mut Vec<u8>, k: BatchEventKind) {
    out.push(match k {
        BatchEventKind::Delivered => 0,
        BatchEventKind::OrderOpened => 1,
        BatchEventKind::OrderAccepted => 2,
        BatchEventKind::OrderShipped => 3,
        BatchEventKind::OrderArrived => 4,
        BatchEventKind::OrderCancelled => 5,
        BatchEventKind::Paused => 6,
        BatchEventKind::Resumed => 7,
        BatchEventKind::PriorityChanged => 8,
        BatchEventKind::VictoryReached => 9,
    });
}

fn event_kind(b: &mut &[u8]) -> Result<BatchEventKind, String> {
    match byte(b)? {
        0 => Ok(BatchEventKind::Delivered),
        1 => Ok(BatchEventKind::OrderOpened),
        2 => Ok(BatchEventKind::OrderAccepted),
        3 => Ok(BatchEventKind::OrderShipped),
        4 => Ok(BatchEventKind::OrderArrived),
        5 => Ok(BatchEventKind::OrderCancelled),
        6 => Ok(BatchEventKind::Paused),
        7 => Ok(BatchEventKind::Resumed),
        8 => Ok(BatchEventKind::PriorityChanged),
        9 => Ok(BatchEventKind::VictoryReached),
        _ => Err("批次事件类型无效".into()),
    }
}

pub(crate) fn put_report(out: &mut Vec<u8>, log: &ReportLog) {
    put_stop(out, log.current_stop());
    put_opt_u64(out, log.current_stop_since_ms());
    let events = log.events();
    out.extend((events.len() as u32).to_le_bytes());
    for ev in events {
        put_u64(out, ev.at_ms);
        put_event_kind(out, ev.kind);
        put_u64(out, ev.actor);
        out.extend(ev.qty.to_le_bytes());
        put_stop(out, ev.reason);
    }
}

pub(crate) fn report(b: &mut &[u8]) -> Result<ReportLog, String> {
    let current_stop = stop(b)?;
    let since = opt_u64(b)?;
    let len = bounded_len(b, MAX_REPORT_EVENTS, 22, "报告事件数量超出上限")?;
    let mut events = Vec::with_capacity(len);
    for _ in 0..len {
        events.push(BatchEvent {
            at_ms: u64_le(b)?,
            kind: event_kind(b)?,
            actor: u64_le(b)?,
            qty: number(b)?,
            reason: stop(b)?,
        });
    }
    Ok(ReportLog::restore(current_stop, since, events)?)
}

fn put_order_status(out: &mut Vec<u8>, s: OrderStatus) {
    out.push(match s {
        OrderStatus::Open => 0,
        OrderStatus::Accepted => 1,
        OrderStatus::Shipped => 2,
        OrderStatus::Arrived => 3,
        OrderStatus::Cancelled => 4,
    });
}

fn order_status(b: &mut &[u8]) -> Result<OrderStatus, String> {
    match byte(b)? {
        0 => Ok(OrderStatus::Open),
        1 => Ok(OrderStatus::Accepted),
        2 => Ok(OrderStatus::Shipped),
        3 => Ok(OrderStatus::Arrived),
        4 => Ok(OrderStatus::Cancelled),
        _ => Err("补货单状态无效".into()),
    }
}

pub(crate) fn put_service(out: &mut Vec<u8>, s: &FilterService) {
    out.extend(s.on_hand().to_le_bytes());
    out.extend(s.reserved().to_le_bytes());
    out.extend(s.in_production().to_le_bytes());
    out.extend(s.in_transit().to_le_bytes());
    put_u64(out, s.current_filter_remaining_ml());
    put_u64(out, s.total_processed_ml());
    put_u64(out, s.next_order_id());
    let orders = s.active_orders();
    out.extend((orders.len() as u32).to_le_bytes());
    for o in orders {
        put_u64(out, o.id);
        out.extend(o.qty.to_le_bytes());
        put_u64(out, o.opened_at_ms);
        put_u64(out, o.terminal_id);
        put_order_status(out, o.state);
    }
    put_u64_set(out, s.settled_orders());
    put_u64_set(out, s.handled_receipts());
    out.push(u8::from(s.out_of_filter()));
    out.extend(s.stable_cycles().to_le_bytes());
    put_opt_u64(out, s.window_start_ms());
    out.push(u8::from(s.window_faulted()));
    put_u64(out, s.window_processed_ml());
}

pub(crate) fn service(b: &mut &[u8]) -> Result<FilterService, String> {
    let on_hand = number(b)?;
    let reserved = number(b)?;
    let in_production = number(b)?;
    let in_transit = number(b)?;
    let rem = u64_le(b)?;
    let total = u64_le(b)?;
    let next_id = u64_le(b)?;
    let len = bounded_len(b, MAX_ACTIVE_ORDERS, 29, "活跃补货单数量超出上限")?;
    let mut active = Vec::with_capacity(len);
    for _ in 0..len {
        active.push(ReplenishOrder {
            id: u64_le(b)?,
            qty: number(b)?,
            opened_at_ms: u64_le(b)?,
            terminal_id: u64_le(b)?,
            state: order_status(b)?,
        });
    }
    let settled = u64_set(b, MAX_SETTLED_ORDERS)?;
    let receipts = u64_set(b, MAX_SETTLED_ORDERS)?;
    let out_of_filter = flag(b)?;
    let stable_cycles = number(b)?;
    let window_start = opt_u64(b)?;
    let window_faulted = flag(b)?;
    let window_processed = u64_le(b)?;
    Ok(FilterService::restore(
        on_hand,
        reserved,
        in_production,
        in_transit,
        rem,
        total,
        next_id,
        active,
        settled,
        receipts,
        out_of_filter,
        stable_cycles,
        window_start,
        window_faulted,
        window_processed,
    )?)
}

pub(crate) fn put_victory(out: &mut Vec<u8>, v: &VictoryState) {
    out.push(u8::from(v.achieved()));
    put_opt_u64(out, v.achieved_at_ms());
    out.extend(v.stable_cycles().to_le_bytes());
}

pub(crate) fn victory(b: &mut &[u8]) -> Result<VictoryState, String> {
    let achieved = flag(b)?;
    let at_ms = opt_u64(b)?;
    let cycles = number(b)?;
    Ok(VictoryState::restore(achieved, at_ms, cycles)?)
}
