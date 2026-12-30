//! 分馏塔的工位登记、馏分出口路由与回压保护。

use super::{ProcessCap, ProcessKind, ProcessSpec, Unit};
use crate::Workshop;
use mw_machine::{transfer_tank, Machine};
use mw_structure::fractionation_tower_blueprint::{Tower, TOWERS};
use mw_structure::PortKind;
use std::sync::{Arc, RwLock, Weak};

const FRACTIONS: [&str; 5] = ["light_gas", "naphtha", "light_oil", "heavy_oil", "bitumen"];
const RESIDUES: [&str; 3] = ["residue_k2", "residue_k3", "residue_k4"];

fn capacity(_: u32) -> ProcessCap {
    ProcessCap {
        slots: 1,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    }
}

const fn spec(tower: Tower, tanks_out: &'static [u32]) -> ProcessSpec {
    ProcessSpec {
        blueprint_id: tower.id,
        controller_block: tower.controller,
        station_block: tower.controller,
        default_kind: ProcessKind {
            tier: tower.layers,
            input_cap: 0,
            output_cap: 0,
            tanks_in: &[8000],
            tanks_out,
        },
        supply_item: None,
        supply_per_batch: 0,
        cap: capacity,
    }
}

pub(super) const TOWER_2: ProcessSpec = spec(TOWERS[0], &[4000; 3]);
pub(super) const TOWER_3: ProcessSpec = spec(TOWERS[1], &[4000; 4]);
pub(super) const TOWER_4: ProcessSpec = spec(TOWERS[2], &[4000; 5]);
pub(super) const TOWER_5: ProcessSpec = spec(TOWERS[3], &[4000; 5]);

#[derive(Clone)]
pub(crate) struct TowerOutlets {
    layers: u8,
    fractions: [Option<u32>; 5],
    residues: [Option<u32>; 3],
}

impl TowerOutlets {
    pub(super) fn for_spec(spec: &ProcessSpec, workshop: &Workshop) -> Option<Self> {
        let tower = TOWERS
            .into_iter()
            .find(|tower| tower.id == spec.blueprint_id)?;
        Some(Self {
            layers: tower.layers,
            fractions: FRACTIONS.map(|key| workshop.fluid_id(key)),
            residues: RESIDUES.map(|key| workshop.fluid_id(key)),
        })
    }

    fn index(&self, fluid: u32, fallback: usize) -> usize {
        let layers = usize::from(self.layers);
        if layers < 5 && self.residues.contains(&Some(fluid)) {
            return layers;
        }
        self.fractions[..layers]
            .iter()
            .position(|&id| id == Some(fluid))
            .map_or(fallback, |index| index.max(fallback))
    }

    pub(super) fn outlet_bit(&self, index: u8) -> u8 {
        if index < self.layers {
            1 << index
        } else if index == self.layers && self.layers < 5 {
            1 << 5
        } else {
            0
        }
    }

    pub(super) fn transfer(&self, unit: &Unit, controller: &Arc<RwLock<Machine>>) {
        let controller = controller.read().unwrap_or_else(|e| e.into_inner());
        let outputs = &controller.tanks_out;
        for (slot, source) in outputs.iter().enumerate() {
            let contents = source.read().unwrap_or_else(|e| e.into_inner()).contents();
            let Some((fluid, _)) = contents else {
                continue;
            };
            let index = self.index(fluid, slot);
            let Some(port) = unit
                .ports
                .iter()
                .find(|p| p.kind == PortKind::FluidOut && usize::from(p.index) == index)
            else {
                continue;
            };
            let Some(machine) = port.machine.as_ref().and_then(Weak::upgrade) else {
                continue;
            };
            let machine = machine.read().unwrap_or_else(|e| e.into_inner());
            if let Some(target) = machine.tanks_out.first() {
                transfer_tank(source, target);
            }
        }
    }
}

/// 缓冲堵塞只限制接新批次，允许已预留产出的批次结算。
pub(super) fn has_blocked_outlet(unit: &Unit) -> bool {
    unit.ports
        .iter()
        .filter(|p| p.kind == PortKind::FluidOut)
        .any(|port| {
            let Some(machine) = port.machine.as_ref().and_then(Weak::upgrade) else {
                return true;
            };
            let machine = machine.read().unwrap_or_else(|e| e.into_inner());
            machine
                .tanks_out
                .first()
                .is_none_or(|tank| tank.read().unwrap_or_else(|e| e.into_inner()).space() == 0)
        })
}
