//! 工艺结构宿主的游戏时间推进、口位搬运与耗材结算。
//! 先确认目标容量，再同步扣源端与入目标端；散架时保留缓冲、预留与在制。

mod supply;
pub(super) use supply::SUPPLY_BUF_CAP;

use super::{SharedState, Unit};
use mw_machine::transfer_tank;
use mw_power::{LoadReq, Power, PowerClient};
use mw_structure::PortKind;
use std::sync::{Arc, RwLock, Weak};

/// 口位与控制器之间按游戏时间搬运的周期（毫秒）。
pub const PROCESS_PERIOD_MS: u64 = 100;

#[derive(Clone, Default)]
pub(super) struct ProcessClient(pub(super) Arc<RwLock<SharedState>>);

impl PowerClient for ProcessClient {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        let mut requests = state.assembly_requests();
        let request = |unit: &Unit| unit.extractor_request(state.extractor_medium);
        requests.extend(state.units.values().filter_map(request));
        requests.extend(state.units.values().filter_map(|u| u.heating_load(now_ms)));
        requests
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        let formed = || state.units.values().filter(|unit| unit.formed);
        let transfer = formed()
            .next()
            .map(|_| (now_ms / PROCESS_PERIOD_MS + 1) * PROCESS_PERIOD_MS);
        let forming = formed()
            .filter_map(|unit| unit.forming.as_ref()?.next_event())
            .filter(|&ready_at| ready_at > now_ms);
        state
            .units
            .values()
            .filter_map(|unit| unit.extractor_event(now_ms))
            .chain(forming)
            .chain(
                state
                    .units
                    .values()
                    .filter_map(|unit| unit.assembly_deadline(now_ms)),
            )
            .chain(
                state
                    .units
                    .values()
                    .filter_map(|u| u.reactor.as_ref()?.next_event(now_ms)),
            )
            .chain(transfer)
            .min()
    }

    fn deliver(&mut self, now_ms: u64) {
        let mut state = self.0.write().unwrap_or_else(|e| e.into_inner());
        let transfer = now_ms % PROCESS_PERIOD_MS == 0 && now_ms != state.last_transfer_ms;
        if transfer {
            state.last_transfer_ms = now_ms;
        }
        let medium = state.extractor_medium;
        let SharedState {
            units, fluid_keys, ..
        } = &mut *state;
        for unit in units.values_mut() {
            if let Some(reactor) = &mut unit.reactor {
                reactor.advance(now_ms);
            }
            unit.deliver_extractor(now_ms, medium);
            if unit.assembly.is_some() {
                unit.assembly_deliver(now_ms);
                continue;
            }
            if !unit.formed {
                set_ctrl_held(unit, true);
                continue;
            }
            if transfer && unit.compartments.is_some() {
                super::compartment_tank::transfer(unit, fluid_keys);
            } else if transfer {
                unit.transfer_in();
                unit.refill_supply();
                unit.transfer_out();
            }
            unit.settle_supply();
            unit.sync_stall();
            unit.sync_budget();
            unit.sync_forming(now_ms);
            let hold = unit.should_hold();
            set_ctrl_held(unit, hold);
        }
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut state = self.0.write().unwrap_or_else(|e| e.into_inner());
        let mut grants = state.assembly_step(now_ms, granted).iter().copied();
        let medium = state.extractor_medium;
        for unit in state.units.values_mut() {
            unit.extractor_step(now_ms, medium, &mut grants);
        }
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

    pub(super) fn transfer_out(&mut self) {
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
                PortKind::FluidOut if self.tower_outlets.is_none() => {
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
        if let Some(outlets) = &self.tower_outlets {
            outlets.transfer(self, &ctrl_arc);
        }
    }
}
