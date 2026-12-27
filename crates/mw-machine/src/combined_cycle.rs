//! Combined cycle: a heat-recovery boiler turns the exhaust of the fuel
//! generators beside it into more power. The warm-up rule lives in
//! `mw_thermal::hrsg`; the warmth is kept in the source's fuel buffer, so it is
//! saved with the rest of the power state. Applied on whole seconds only.

use crate::factory::Factory;
use mw_thermal::hrsg::{Hrsg, Pressure};

/// What one boiler does in one second: grid source, new output, new warmth.
pub(crate) struct Change {
    pub source: usize,
    pub output: u64,
    pub warmth: u64,
}

impl Factory {
    pub(crate) fn combined_cycle_changes(&self, second: u64) -> Vec<Change> {
        let grid = self.plant.grid();
        let flows = self.plant.flows();
        let mut claimed = std::collections::BTreeSet::new();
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
            let (power, _) = boiler.step(second, exhaust, 0);
            out.push(Change {
                source,
                output: power.min(max),
                warmth: boiler.warmth_s,
            });
        }
        out
    }

    pub(crate) fn apply_combined_cycle(&mut self, changes: Vec<Change>) {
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
