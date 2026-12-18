use crate::machine::Machine;
use mw_power::{Allocation, Allocator, Grid, LoadReq, Wait};

/// Machines plus the grid that powers them, advanced on one integer clock.
///
/// Each step settles in the shared order: running batches are served before new
/// ones, ordered by machine then batch sequence. A new batch starts only if the
/// grid grants its whole power, so no material is taken for a batch that cannot run.
pub struct Plant {
    grid: Grid,
    machines: Vec<Machine>,
    allocator: Box<dyn Allocator>,
    now: u64,
}

impl Plant {
    pub fn new(grid: Grid, allocator: Box<dyn Allocator>) -> Self {
        Self {
            grid,
            machines: Vec::new(),
            allocator,
            now: 0,
        }
    }

    pub fn add_machine(&mut self, machine: Machine) -> usize {
        self.machines.push(machine);
        self.machines.len() - 1
    }

    pub fn machine(&self, index: usize) -> &Machine {
        &self.machines[index]
    }

    pub fn machine_mut(&mut self, index: usize) -> &mut Machine {
        &mut self.machines[index]
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn grid_mut(&mut self) -> &mut Grid {
        &mut self.grid
    }

    pub fn now_ms(&self) -> u64 {
        self.now
    }

    /// Allocate power, then start the new batches that received it.
    fn solve(&mut self) -> (Allocation, Vec<Vec<bool>>) {
        let mut loads: Vec<LoadReq> = Vec::new();
        let mut keys: Vec<(usize, bool)> = Vec::new();
        for (m, machine) in self.machines.iter().enumerate() {
            for batch in &machine.batches {
                loads.push(machine.load(loads.len(), batch.mode, batch.min_tier));
                keys.push((m, false));
            }
        }
        let mut starts = Vec::new();
        for (m, machine) in self.machines.iter().enumerate() {
            if let (Ok(n), Some((mode, min_tier))) = (machine.startable(), machine.candidate()) {
                starts.push((m, n));
                for _ in 0..n {
                    loads.push(machine.load(loads.len(), mode, min_tier));
                    keys.push((m, true));
                }
            }
        }
        let alloc = self.grid.allocate(self.allocator.as_ref(), &loads);
        let mut powered: Vec<Vec<bool>> = self
            .machines
            .iter()
            .map(|m| vec![false; m.batches.len()])
            .collect();
        let mut cursor = vec![0usize; self.machines.len()];
        let mut waits = vec![Wait::None; self.machines.len()];
        let mut granted_new = vec![0u64; self.machines.len()];
        for (result, &(m, is_new)) in alloc.loads.iter().zip(&keys) {
            let ok = result.granted == loads[result.id].demand;
            if is_new {
                granted_new[m] += u64::from(ok);
            } else {
                powered[m][cursor[m]] = ok;
                cursor[m] += 1;
            }
            if !ok && waits[m] == Wait::None {
                waits[m] = result.wait;
            }
        }
        for &(m, _) in &starts {
            self.machines[m].start(granted_new[m]);
            powered[m].extend(std::iter::repeat_n(true, granted_new[m] as usize));
        }
        for (machine, wait) in self.machines.iter_mut().zip(waits) {
            machine.last_wait = wait;
        }
        (alloc, powered)
    }

    /// Run to `target_ms`. Same inputs give the same state however the span is cut.
    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        if target_ms < self.now {
            return Err("cannot move game time backwards");
        }
        loop {
            let (alloc, powered) = self.solve();
            if self.now == target_ms {
                return Ok(());
            }
            let mut dt = target_ms - self.now;
            if let Some(e) = self.grid.next_event_ms(&alloc) {
                dt = dt.min(e);
            }
            for (machine, on) in self.machines.iter().zip(&powered) {
                if let Some(e) = machine.next_event_ms(on) {
                    dt = dt.min(e);
                }
            }
            self.grid.advance(&alloc, dt);
            for (machine, on) in self.machines.iter_mut().zip(&powered) {
                machine.advance(dt, on);
            }
            self.now += dt;
        }
    }
}
