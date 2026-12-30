//! 工艺结构宿主的游戏时间推进、口位搬运与耗材结算。
//! 先确认目标容量，再同步扣源端与入目标端；散架时保留缓冲、预留与在制。

use super::{SharedState, Unit};
use mw_machine::{transfer_tank, Dropped};
use mw_power::{LoadReq, Power, PowerClient};
use mw_structure::PortKind;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock, Weak};

/// 口位与控制器之间按游戏时间搬运的周期（毫秒）。
pub const PROCESS_PERIOD_MS: u64 = 100;
/// 耗材口与控制器的默认缓冲上限（件）。
pub(super) const SUPPLY_BUF_CAP: u32 = 64;

#[derive(Clone, Default)]
pub(super) struct ProcessClient(pub(super) Arc<RwLock<SharedState>>);

impl PowerClient for ProcessClient {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        state.assembly_requests()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let state = self.0.read().unwrap_or_else(|e| e.into_inner());
        let active = state.units.values().any(|u| u.formed);
        let transfer = active.then(|| (now_ms / PROCESS_PERIOD_MS + 1) * PROCESS_PERIOD_MS);
        state
            .units
            .values()
            .filter_map(|unit| unit.assembly_deadline(now_ms))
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
            if unit.assembly.is_some() {
                unit.assembly_deliver(now_ms);
                continue;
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
        state.assembly_step(now_ms, granted);
    }
}

fn set_ctrl_held(unit: &Unit, held: bool) {
    let Some(ctrl) = unit.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
        return;
    };
    let mut ctrl = ctrl.write().unwrap_or_else(|e| e.into_inner());
    ctrl.set_held(held);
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

    fn refill_supply(&mut self) {
        let Some(item) = self.supply_item else {
            return;
        };
        if self.supply_per_batch == 0 {
            return;
        }
        for port in self.ports.iter().filter(|p| p.kind == PortKind::Supply) {
            let need = SUPPLY_BUF_CAP.saturating_sub(self.supply_buf);
            if need == 0 {
                break;
            }
            let Some(port_arc) = port.machine.as_ref().and_then(Weak::upgrade) else {
                continue;
            };
            let mut p = port_arc.write().unwrap_or_else(|e| e.into_inner());
            self.supply_buf += p.input.extract(item, need);
        }
    }

    pub(super) fn settle_supply(&mut self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let next_seq = ctrl_arc
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_seq();
        if next_seq > self.last_seq {
            let started = next_seq - self.last_seq;
            self.last_seq = next_seq;
            if self.supply_per_batch > 0 {
                let due = started
                    .saturating_mul(u64::from(self.supply_per_batch))
                    .min(u64::from(u32::MAX)) as u32;
                self.supply_owed = self.supply_owed.saturating_add(due);
            }
        } else if next_seq < self.last_seq {
            self.last_seq = next_seq;
        }
        if self.supply_owed > 0 {
            let paid = self.supply_buf.min(self.supply_owed);
            self.supply_buf -= paid;
            self.supply_owed -= paid;
        }
    }

    pub(super) fn sync_budget(&self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let budget = if self.supply_per_batch == 0 {
            None
        } else if self.supply_owed > 0 {
            Some(0)
        } else {
            Some(u64::from(self.supply_buf / self.supply_per_batch))
        };
        ctrl_arc
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .set_start_budget(budget);
    }

    pub(super) fn sync_stall(&mut self) {
        if !self.formed {
            self.stall = super::ProcessStall::Unformed;
            return;
        }
        if self.supply_per_batch > 0
            && (self.supply_owed > 0 || self.supply_buf < self.supply_per_batch)
        {
            self.stall = super::ProcessStall::MissingSupply;
            return;
        }
        if self.energy_port.is_some() && self.energy_node.is_none() {
            self.stall = super::ProcessStall::NoPowerPort;
            return;
        }
        self.stall = super::ProcessStall::None;
    }

    pub(super) fn should_hold(&self) -> bool {
        matches!(
            self.stall,
            super::ProcessStall::Unformed | super::ProcessStall::NoPowerPort
        )
    }
}

/// 拆除控制器时把缓存耗材退回存活的耗材口，放不下的部分转为掉落物。
pub(super) fn refund_supply(pos: BlockPos, unit: Unit, dropped: &mut Vec<Dropped>) {
    let Some(item) = unit.supply_item else {
        return;
    };
    let mut rem = unit.supply_buf;
    if rem == 0 {
        return;
    }
    for port in unit.ports.iter().filter(|p| p.kind == PortKind::Supply) {
        if rem == 0 {
            break;
        }
        if let Some(m) = port.machine.as_ref().and_then(Weak::upgrade) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            let put = m.input.insert(item, rem);
            rem -= put;
        }
    }
    if rem > 0 {
        dropped.push(Dropped {
            pos,
            items: vec![(item, rem)],
            fluids: Vec::new(),
        });
    }
}
