//! Saving and restoring the in-transit state of a [`FluidLine`].

use super::FluidLine;
use crate::FluidId;

impl FluidLine {
    /// Snapshot fluid volumes, rate budgets and clock.
    pub fn capture(&self) -> FluidLineState {
        FluidLineState {
            volume: self.volume.clone(),
            budget: self.budget.clone(),
            entry_budget: self.entry_budget,
            fluid: self.fluid,
            pending_ms: self.pending_ms,
            now_ms: self.now_ms,
        }
    }

    /// Restore fluid volumes, rate budgets and clock when segment lengths match.
    pub fn restore(&mut self, s: FluidLineState) -> Result<(), &'static str> {
        let n = self.segs.len();
        if s.volume.len() != n || s.budget.len() != n {
            return Err("segment count mismatch");
        }
        self.volume = s.volume;
        self.budget = s.budget;
        self.entry_budget = s.entry_budget;
        self.fluid = s.fluid;
        self.pending_ms = s.pending_ms;
        self.now_ms = s.now_ms;
        Ok(())
    }
}

/// Captured in-transit state and fractional budgets of a [`FluidLine`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidLineState {
    /// Fluid volume in each segment, in millilitres.
    pub volume: Vec<u32>,
    /// Carried-over fractional flow budget for each segment.
    pub budget: Vec<u32>,
    /// Carried-over fractional flow budget for the entry segment.
    pub entry_budget: u32,
    /// Fluid kind occupying the line, if any.
    pub fluid: Option<FluidId>,
    /// Unsettled milliseconds accumulated toward the next tick.
    pub pending_ms: u64,
    /// Game clock of the last completed tick, in milliseconds.
    pub now_ms: u64,
}
