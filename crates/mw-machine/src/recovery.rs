//! Waste-heat recovery: a unit returns part of what the running machines beside
//! it draw. Read only on whole seconds, so slicing of time cannot change it.

use crate::factory::Factory;
use crate::view::MachineView;

/// Part of the neighbours' draw that comes back.
const SHARE: u64 = 4;

impl Factory {
    /// Sources whose recovered power differs from what the grid holds.
    pub(crate) fn recovery_changes(&self) -> Vec<(usize, u64)> {
        let mut out = Vec::new();
        for (pos, source, max) in self.power.recovery_units() {
            let drawn: u64 = crate::world_input::FACES
                .into_iter()
                .filter_map(|d| self.machines.machine_at(pos.offset(d)))
                .map(|id| {
                    let machine = self.plant.machine(id);
                    machine.batches().iter().map(|b| b.power).sum::<u64>()
                        * u64::from(machine.status() == crate::view::Status::Running)
                })
                .sum();
            let power = max.min(drawn / SHARE);
            if self.plant.grid().free_output(source) != power {
                out.push((source, power));
            }
        }
        out
    }
}
