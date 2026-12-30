//! 工艺耗材缓冲、开批预算及拆机时的库存归还。

use super::super::{reactor, ProcessStall, Unit};
use mw_machine::Dropped;
use mw_structure::PortKind;
use mw_world::BlockPos;
use std::sync::Weak;

/// 耗材口与控制器的默认缓冲上限（件）。
pub(in crate::process_site) const SUPPLY_BUF_CAP: u32 = 64;

impl Unit {
    pub(in crate::process_site) fn refill_supply(&mut self) {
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

    pub(in crate::process_site) fn settle_supply(&mut self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let next_seq = ctrl_arc
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_seq();
        if next_seq > self.last_seq {
            let started = if self.reactor.is_some() {
                reactor::charges(next_seq) - reactor::charges(self.last_seq)
            } else {
                next_seq - self.last_seq
            };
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

    pub(in crate::process_site) fn sync_budget(&self) {
        let Some(ctrl_arc) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let budget = if matches!(
            self.stall,
            ProcessStall::Heating | ProcessStall::CoilTooCold
        ) {
            Some(0)
        } else {
            self.supply_budget()
        };
        ctrl_arc
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .set_start_budget(budget);
    }

    fn supply_budget(&self) -> Option<u64> {
        if self.supply_per_batch == 0 {
            return None;
        }
        if self.supply_owed > 0 {
            return Some(0);
        }
        let available = u64::from(self.supply_buf / self.supply_per_batch);
        Some(if self.reactor.is_some() {
            reactor::budget(self.last_seq, available)
        } else {
            available
        })
    }

    pub(in crate::process_site) fn sync_stall(&mut self) {
        if !self.formed {
            self.stall = ProcessStall::Unformed;
            return;
        }
        if self.supply_budget() == Some(0) {
            self.stall = if self.reactor.is_some() {
                ProcessStall::MissingCatalyst
            } else {
                ProcessStall::MissingSupply
            };
            return;
        }
        if self.energy_port.is_some() && self.energy_node.is_none() {
            self.stall = ProcessStall::NoPowerPort;
            return;
        }
        self.stall = self
            .reactor
            .as_ref()
            .zip(self.ctrl_machine.as_ref().and_then(Weak::upgrade))
            .and_then(|(reactor, ctrl)| {
                reactor.stall(&ctrl.read().unwrap_or_else(|e| e.into_inner()))
            })
            .unwrap_or(ProcessStall::None);
    }

    pub(in crate::process_site) fn should_hold(&self) -> bool {
        matches!(
            self.stall,
            ProcessStall::Unformed | ProcessStall::NoPowerPort
        )
    }
}

/// 拆除控制器时把缓存耗材退回存活的耗材口，放不下的部分转为掉落物。
pub(in crate::process_site) fn refund_supply(
    pos: BlockPos,
    unit: Unit,
    dropped: &mut Vec<Dropped>,
) {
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
