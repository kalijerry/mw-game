//! Combined cycle: a heat-recovery boiler turns the exhaust of the fuel
//! generators beside it into more power. The warm-up rule lives in
//! `mw_thermal::hrsg`; the warmth is kept in the source's fuel buffer, so it is
//! saved with the rest of the power state. Applied on whole seconds only.
//!
//! A steam port is a machine beside a boiler whose first input tank takes
//! extracted steam. The host says where the ports are; the boiler extracts only
//! as much as they have room for, and generates that much less.

use crate::factory::Factory;
use mw_logistics::store::Tank;
use mw_thermal::hrsg::{Hrsg, Pressure, STEAM_ML_PER_POWER};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// Where extracted steam may go. Derived from the host's state, not saved.
#[derive(Default)]
pub(crate) struct SteamPorts {
    fluid: u32,
    at: BTreeSet<BlockPos>,
    /// Millilitres each boiler sent in the last whole second.
    sent: BTreeMap<BlockPos, u64>,
}

/// What one boiler does in one second: grid source, new output, new warmth.
pub(crate) struct Change {
    pub source: usize,
    pos: BlockPos,
    pub output: u64,
    pub warmth: u64,
    /// Millilitres of steam and the tanks that had room for them.
    steam: (u64, Vec<Arc<RwLock<Tank>>>),
}

/// Room left for `fluid` in `tank`, in millilitres.
fn room(tank: &RwLock<Tank>, fluid: u32) -> u64 {
    let tank = tank.read().unwrap_or_else(|e| e.into_inner());
    let other = tank.contents().is_some_and(|(held, _)| held != fluid);
    if other {
        0
    } else {
        u64::from(tank.space())
    }
}

impl Factory {
    /// Say which machines take steam of fluid `fluid` from a boiler beside
    /// them. Replaces the previous set; call it again whenever it changes.
    pub fn set_steam_ports(&mut self, fluid: u32, at: impl IntoIterator<Item = BlockPos>) {
        self.steam_ports.fluid = fluid;
        self.steam_ports.at = at.into_iter().collect();
    }

    /// Millilitres of steam the boiler at `pos` sent to its ports in the last
    /// whole second; zero when it is not extracting.
    pub fn steam_sent(&self, pos: BlockPos) -> u64 {
        self.steam_ports.sent.get(&pos).copied().unwrap_or(0)
    }

    pub(crate) fn combined_cycle_changes(&self, second: u64) -> Vec<Change> {
        let grid = self.plant.grid();
        let flows = self.plant.flows();
        let mut claimed = BTreeSet::new();
        let mut ported = BTreeSet::new();
        let fluid = self.steam_ports.fluid;
        let mut out = Vec::new();
        for (pos, source, max, stages) in self.power.hrsg_units() {
            let exhaust: u64 = crate::world_input::FACES
                .into_iter()
                .map(|d| pos.offset(d))
                .filter_map(|p| Some((p, self.power.burner_source(p)?)))
                .filter(|&(p, _)| claimed.insert(p))
                .map(|(_, i)| flows.source_out.get(i).copied().unwrap_or(0))
                .sum();
            let mut boiler = Hrsg {
                pressure: if stages >= 3 {
                    Pressure::Triple
                } else {
                    Pressure::Double
                },
                warmth_s: grid.fuel(source),
            };
            let tanks: Vec<_> = crate::world_input::FACES
                .into_iter()
                .map(|d| pos.offset(d))
                .filter(|p| self.steam_ports.at.contains(p) && ported.insert(*p))
                .filter_map(|p| self.machine_tank(self.machines.machine_at(p)?, false, 0))
                .collect();
            let space: u64 = tanks.iter().map(|t| room(t, fluid)).sum();
            let (power, heat) = boiler.step(second, exhaust, space / STEAM_ML_PER_POWER);
            out.push(Change {
                source,
                pos,
                output: power.min(max),
                warmth: boiler.warmth_s,
                steam: (heat * STEAM_ML_PER_POWER, tanks),
            });
        }
        out
    }

    pub(crate) fn apply_combined_cycle(&mut self, changes: Vec<Change>) {
        let fluid = self.steam_ports.fluid;
        for (mut left, tanks) in changes.iter().map(|c| (c.steam.0, &c.steam.1)) {
            for tank in tanks {
                let take = u32::try_from(left).unwrap_or(u32::MAX);
                if take > 0 && room(tank, fluid) > 0 {
                    let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                    left -= u64::from(tank.fill(fluid, take).unwrap_or(0));
                }
            }
        }
        self.steam_ports.sent = changes
            .iter()
            .filter(|c| c.steam.0 > 0)
            .map(|c| (c.pos, c.steam.0))
            .collect();
        let grid = self.plant.grid_mut();
        for c in changes {
            if grid.free_output(c.source) != c.output {
                grid.set_free_output(c.source, c.output);
            }
            if grid.fuel(c.source) != c.warmth {
                grid.take_fuel(c.source);
                grid.add_fuel(c.source, c.warmth);
            }
        }
    }
}
