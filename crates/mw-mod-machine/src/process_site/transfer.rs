//! 工艺结构宿主的时钟推进与口位搬运：挂在 `PowerClient` 上，只依赖整数游戏毫秒。
//!
//! 每隔 [`PROCESS_PERIOD_MS`] 毫秒执行一次口位与控制器之间的搬运；物品与流体均先确认目标
//! 剩余容量，再同步扣源端与入目标端，确保每批货只归属一处。耗材检查与 `held` 暂停在每次
//! `deliver` 时刻立即核对，散架或耗材不足时冻结控制器并保留全部在制批次、预留和缓冲。

use super::{SharedState, Unit};

mod supply;
use mw_machine::transfer_tank;
use mw_power::{LoadReq, Power, PowerClient};
use mw_structure::PortKind;
use std::sync::{Arc, RwLock, Weak};
pub(super) use supply::{refund_supply, SUPPLY_BUF_CAP};

/// 口位与控制器之间按游戏时间搬运的周期（毫秒）。
pub const PROCESS_PERIOD_MS: u64 = 100;

#[derive(Clone, Default)]
pub(super) struct ProcessClient(pub(super) Arc<RwLock<SharedState>>);

impl PowerClient for ProcessClient {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        state
            .units
            .values()
            .filter_map(|u| u.heating_load(now_ms))
            .collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        let transfer = state
            .units
            .values()
            .any(|u| u.formed)
            .then(|| now_ms.checked_add(PROCESS_PERIOD_MS - now_ms % PROCESS_PERIOD_MS))
            .flatten();
        state
            .units
            .values()
            .filter_map(|u| u.reactor.as_ref()?.next_event(now_ms))
            .chain(transfer)
            .min()
    }

    fn deliver(&mut self, now_ms: u64) {
        let mut state = self.0.write().unwrap_or_else(|e| e.into_inner());
        let transfer = now_ms % PROCESS_PERIOD_MS == 0 && now_ms != state.last_transfer_ms;
        if transfer {
            state.last_transfer_ms = now_ms;
        }
        for unit in state.units.values_mut() {
            if let Some(reactor) = &mut unit.reactor {
                reactor.advance(now_ms);
            }
            if !unit.formed {
                set_ctrl_held(unit, true);
                continue;
            }
            if transfer {
                unit.transfer_in();
                unit.refill_supply();
                unit.transfer_out();
            }
            unit.settle_supply();
            unit.sync_stall();
            unit.sync_budget();
            let hold = unit.should_hold();
            set_ctrl_held(unit, hold);
        }
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut state = self.0.write().unwrap_or_else(|e| e.into_inner());
        let mut grants = granted.iter().copied();
        for unit in state.units.values_mut().filter(|u| u.reactor.is_some()) {
            unit.apply_heating_grant(now_ms, &mut grants);
        }
    }
}

pub(super) fn set_ctrl_held(unit: &Unit, held: bool) {
    let Some(ctrl) = unit.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
        return;
    };
    let mut ctrl = ctrl.write().unwrap_or_else(|e| e.into_inner());
    let hold_for_heat = unit.reactor.as_ref().is_some_and(|r| r.hold_running(&ctrl));
    ctrl.set_held(held || hold_for_heat);
}

fn move_items(from: &mut mw_machine::Inventory, to: &mut mw_machine::Inventory, filter: &[u32]) {
    let present: Vec<(u32, u32)> = from.items();
    for (item, avail) in present {
        if avail == 0 || (!filter.is_empty() && !filter.contains(&item)) {
            continue;
        }
        let room = to.space(item);
        let want = avail.min(room);
        if want == 0 {
            continue;
        }
        let taken = from.extract(item, want);
        let put = to.insert(item, taken);
        if put < taken {
            from.insert(item, taken - put);
        }
    }
}

impl Unit {
    fn transfer_in(&mut self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        for port in &self.ports {
            let Some(port_arc) = port.machine.as_ref().and_then(Weak::upgrade) else {
                continue;
            };
            if Arc::ptr_eq(&ctrl_arc, &port_arc) {
                continue;
            }
            match port.kind {
                PortKind::ItemIn => {
                    let mut p = port_arc.write().unwrap_or_else(|e| e.into_inner());
                    let mut c = ctrl_arc.write().unwrap_or_else(|e| e.into_inner());
                    move_items(&mut p.input, &mut c.input, &self.accepted_inputs);
                }
                PortKind::FluidIn => {
                    let slot = usize::from(port.index);
                    let src = port_arc
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .tanks_in
                        .first()
                        .cloned();
                    let dst = ctrl_arc
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .tanks_in
                        .get(slot)
                        .cloned();
                    if let (Some(src), Some(dst)) = (src, dst) {
                        transfer_tank(&src, &dst);
                    }
                }
                _ => {}
            }
        }
    }

    fn transfer_out(&mut self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        for port in &self.ports {
            let Some(port_arc) = port.machine.as_ref().and_then(Weak::upgrade) else {
                continue;
            };
            if Arc::ptr_eq(&ctrl_arc, &port_arc) {
                continue;
            }
            match port.kind {
                PortKind::ItemOut => {
                    let mut c = ctrl_arc.write().unwrap_or_else(|e| e.into_inner());
                    let mut p = port_arc.write().unwrap_or_else(|e| e.into_inner());
                    move_items(&mut c.output, &mut p.output, &[]);
                }
                PortKind::FluidOut => {
                    let slot = usize::from(port.index);
                    let src = ctrl_arc
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .tanks_out
                        .get(slot)
                        .cloned();
                    let dst = port_arc
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .tanks_out
                        .first()
                        .cloned();
                    if let (Some(src), Some(dst)) = (src, dst) {
                        transfer_tank(&src, &dst);
                    }
                }
                _ => {}
            }
        }
    }
}
