//! 分格罐的独立液体账本，以及成形后编号端口与储液格之间的搬运。

use super::{PortEntry, ProcessCap, ProcessKind, ProcessSite, ProcessSpec, Unit};
use crate::Workshop;
use mw_machine::industry_misc::tank::{CompartmentTank, TankError, CELL_T1_ML};
use mw_machine::{Dropped, FluidId};
use mw_structure::compartment_tank_blueprint::{
    COMPARTMENT_CELLS, COMPARTMENT_TANK_CTRL, COMPARTMENT_TANK_ID,
};
use mw_structure::PortKind;
use mw_world::{BlockId, BlockPos};
use std::sync::Weak;

mod codec;
mod configuration;
mod legacy_t1;
pub(super) use codec::{load, save};

pub(super) type Compartments = CompartmentTank<FluidId>;

pub(super) const SPEC: ProcessSpec = ProcessSpec {
    blueprint_id: COMPARTMENT_TANK_ID,
    controller_block: COMPARTMENT_TANK_CTRL,
    station_block: COMPARTMENT_TANK_CTRL,
    default_kind: ProcessKind {
        tier: 1,
        input_cap: 0,
        output_cap: 0,
        tanks_in: &[],
        tanks_out: &[],
    },
    supply_item: None,
    supply_per_batch: 0,
    cap: |_| ProcessCap {
        slots: 1,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    },
};

pub(super) fn replace_unit(
    site: &ProcessSite,
    old: BlockId,
    new: BlockId,
    current: Option<&Unit>,
) -> bool {
    // The host replays remembered controllers as AIR -> controller after loading their state.
    if old == mw_world::AIR
        && current.is_some_and(|u| site.by_block.get(&new) == Some(&u.spec_idx))
    {
        return false;
    }
    !site.is_controller(new)
        || [old, new]
            .iter()
            .filter_map(|block| site.by_block.get(block))
            .any(|&index| site.specs[index].blueprint_id == COMPARTMENT_TANK_ID)
}

pub(super) fn fluid_keys(shop: &Workshop, specs: &[ProcessSpec]) -> Vec<String> {
    if specs.iter().any(|s| s.blueprint_id == COMPARTMENT_TANK_ID) {
        (1..)
            .map_while(|id| shop.fluid_key(id).map(str::to_owned))
            .collect()
    } else {
        Vec::new()
    }
}

fn fluid_key(keys: &[String], id: FluidId) -> Option<&str> {
    keys.get((id as usize).checked_sub(1)?).map(String::as_str)
}

pub(super) fn new(spec: &ProcessSpec) -> Option<Compartments> {
    (spec.blueprint_id == COMPARTMENT_TANK_ID)
        .then(|| Compartments::with_cells(usize::from(COMPARTMENT_CELLS), CELL_T1_ML))
}

pub(super) fn transfer(unit: &mut Unit, fluids: &[String]) {
    let Some(tank) = &mut unit.compartments else {
        return;
    };
    for port in &unit.ports {
        if port.kind == PortKind::FluidIn && port.index < COMPARTMENT_CELLS {
            receive(tank, port, fluids);
        }
    }
    for port in &unit.ports {
        if port.kind == PortKind::FluidIn && port.index == COMPARTMENT_CELLS {
            receive(tank, port, fluids);
        }
    }
    for port in &unit.ports {
        if port.kind == PortKind::FluidOut {
            send(tank, port);
        }
    }
}

fn receive(tank: &mut Compartments, port: &PortEntry, fluids: &[String]) {
    let Some(machine) = port.machine.as_ref().and_then(Weak::upgrade) else {
        return;
    };
    let source = machine
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .tanks_in
        .first()
        .cloned();
    let Some(source) = source else {
        return;
    };
    let mut source = source.write().unwrap_or_else(|e| e.into_inner());
    let Some((fluid, available)) = source.contents() else {
        return;
    };
    if fluid_key(fluids, fluid).is_none() {
        return;
    }
    let volume = u64::from(available);
    let index = usize::from(port.index);
    let reservation = if port.index == COMPARTMENT_CELLS {
        tank.reserve_kind(fluid, volume)
    } else {
        tank.reserve_at(index, fluid, volume).map(|()| index)
    };
    let Ok(index) = reservation else {
        return;
    };
    let pulled = source.drain(available);
    debug_assert_eq!(pulled, Some((fluid, available)));
    tank.fill(index, volume).expect("just reserved this volume");
}

fn send(tank: &mut Compartments, port: &PortEntry) {
    let index = usize::from(port.index);
    let Some(&fluid) = tank.kind(index) else {
        return;
    };
    let Some((held, _)) = tank.volumes(index) else {
        return;
    };
    if held == 0 {
        return;
    }
    let Some(machine) = port.machine.as_ref().and_then(Weak::upgrade) else {
        return;
    };
    let target = machine
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .tanks_out
        .first()
        .cloned();
    if let Some(target) = target {
        let mut target = target.write().unwrap_or_else(|e| e.into_inner());
        let sent = target.fill(fluid, held as u32).unwrap_or(0);
        tank.drain(index, u64::from(sent))
            .expect("sent from held volume");
    }
}

pub(super) fn drop_contents(pos: BlockPos, unit: &Unit, dropped: &mut Vec<Dropped>) {
    let Some(tank) = &unit.compartments else {
        return;
    };
    let fluids: Vec<_> = (0..usize::from(COMPARTMENT_CELLS))
        .filter_map(|index| {
            let &fluid = tank.kind(index)?;
            let (held, _) = tank.volumes(index)?;
            (held > 0).then_some((fluid, held as u32))
        })
        .collect();
    if !fluids.is_empty() {
        dropped.push(Dropped {
            pos,
            items: Vec::new(),
            fluids,
        });
    }
}

impl ProcessSite {
    /// 分格罐各格的流体编号、实存和预留毫升，按编号升序。未成形时也保留可读。
    pub fn compartment_volumes(&self, pos: BlockPos) -> Option<Vec<(Option<FluidId>, u32, u32)>> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let tank = state.units.get(&pos)?.compartments.as_ref()?;
        Some(
            (0..usize::from(COMPARTMENT_CELLS))
                .map(|index| {
                    let (held, reserved) = tank.volumes(index).expect("known cell");
                    (tank.kind(index).copied(), held as u32, reserved as u32)
                })
                .collect(),
        )
    }

    /// 为已成形的分格罐预留指定格或自动选格。编号从零开始，预留不算入实存。
    pub fn reserve_compartment(
        &mut self,
        pos: BlockPos,
        cell: Option<usize>,
        fluid: FluidId,
        ml: u32,
    ) -> Result<usize, TankError> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if fluid_key(&state.fluid_keys, fluid).is_none() {
            return Err(TankError::UnknownFluid);
        }
        let tank = formed_tank(&mut state, pos)?;
        let volume = u64::from(ml);
        match cell {
            Some(index) => tank.reserve_at(index, fluid, volume).map(|()| index),
            None => tank.reserve_kind(fluid, volume),
        }
    }

    /// 将已预留的同种流体记入实存。调用方须在同一操作中扣除源账上的流体。
    pub fn deliver_compartment(
        &mut self,
        pos: BlockPos,
        cell: usize,
        fluid: FluidId,
        ml: u32,
    ) -> Result<(), TankError> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let tank = formed_tank(&mut state, pos)?;
        if tank.kind(cell) != Some(&fluid) {
            return Err(TankError::WrongFluid(cell));
        }
        tank.fill(cell, u64::from(ml))
    }

    /// 取消同种流体的预留；散架时也可归还尚未交付的空间。
    pub fn release_compartment(
        &mut self,
        pos: BlockPos,
        cell: usize,
        fluid: FluidId,
        ml: u32,
    ) -> Result<(), TankError> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let tank = state
            .units
            .get_mut(&pos)
            .and_then(|u| u.compartments.as_mut())
            .ok_or(TankError::Unavailable)?;
        if tank.kind(cell) != Some(&fluid) {
            return Err(TankError::WrongFluid(cell));
        }
        tank.release(cell, u64::from(ml))
    }
}

fn formed_tank(
    state: &mut super::SharedState,
    pos: BlockPos,
) -> Result<&mut Compartments, TankError> {
    state
        .units
        .get_mut(&pos)
        .filter(|u| u.formed)
        .and_then(|u| u.compartments.as_mut())
        .ok_or(TankError::Unavailable)
}
