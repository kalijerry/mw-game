//! Deterministic, single-press / single-assembler reference model for M0.
#![forbid(unsafe_code)]

use mw_core::{Delivery, Order, PowerCommand, Recipe, Snapshot};
use std::collections::{HashSet, VecDeque};

/// All mutable state is local to the line. Counts inside the line are whole batches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    order: Order,
    recipe: Recipe,
    pending: VecDeque<PowerCommand>,
    now: u64,
    powered: bool,
    press_progress: u64,
    pressed: u64,
    arrivals: VecDeque<u64>,
    waiting: u64,
    assembly_end: Option<u64>,
    delivered: u64,
    completed_at: Option<u64>,
    // Finish time of the last *already dispatched* batch on this FIFO route.
    committed_end: u64,
}

impl Line {
    pub fn new(
        order: Order,
        recipe: Recipe,
        mut commands: Vec<PowerCommand>,
    ) -> Result<Self, &'static str> {
        if order.batch_units == 0 || order.units == 0 || order.units % order.batch_units != 0 {
            return Err("units must be a positive multiple of positive batch_units");
        }
        if recipe.press_batch_ms == 0 {
            return Err("press_batch_ms must be positive");
        }
        if recipe.transport_ms == 0 {
            return Err("transport_ms must be positive");
        }
        if recipe.assembly_batch_ms == 0 {
            return Err("assembly_batch_ms must be positive");
        }
        let mut ids = HashSet::new();
        if commands.iter().any(|c| c.seq == 0 || !ids.insert(c.seq)) {
            return Err("seq must be positive and unique within a case");
        }
        commands.sort_unstable_by_key(|c| (c.at_ms, c.seq));

        // Bound all deadlines, even if every operation were performed serially
        // after the final command. Queries after completion can still use u64::MAX.
        let last = commands.last().map_or(0, |c| c.at_ms);
        recipe
            .press_batch_ms
            .checked_add(recipe.transport_ms)
            .and_then(|v| v.checked_add(recipe.assembly_batch_ms))
            .and_then(|v| v.checked_mul(order.units / order.batch_units))
            .and_then(|v| v.checked_add(last))
            .ok_or("simulation time exceeds the u64 millisecond range")?;

        let mut line = Self {
            order,
            recipe,
            pending: commands.into(),
            now: 0,
            powered: true,
            press_progress: 0,
            pressed: 0,
            arrivals: VecDeque::new(),
            waiting: 0,
            assembly_end: None,
            delivered: 0,
            completed_at: None,
            committed_end: 0,
        };
        line.apply_commands();
        Ok(line)
    }

    pub fn now_ms(&self) -> u64 {
        self.now
    }

    pub fn completed_at_ms(&self) -> Option<u64> {
        self.completed_at
    }

    fn batches(&self) -> u64 {
        self.order.units / self.order.batch_units
    }

    fn pressing(&self) -> bool {
        self.pressed < self.batches() && (self.powered || self.press_progress > 0)
    }

    /// Next actual event, or None if finished or blocked without a wake-up.
    pub fn next_event_ms(&self) -> Option<u64> {
        let press_end = (self.powered && self.pressed < self.batches())
            .then(|| self.now + (self.recipe.press_batch_ms - self.press_progress));
        [
            press_end,
            self.arrivals.front().copied(),
            self.assembly_end,
            self.pending.front().map(|cmd| cmd.at_ms),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Move forward, processing a whole timestamp before returning a snapshot.
    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        if target_ms < self.now {
            return Err("cannot move game time backwards");
        }
        while self.now < target_ms {
            let end = self.next_event_ms().map_or(target_ms, |t| t.min(target_ms));
            if self.powered && self.pressed < self.batches() {
                self.press_progress += end - self.now;
            }
            self.now = end;
            self.complete_and_arrive();
            self.apply_commands();
            // A powered, unfinished press starts/resumes implicitly. The
            // assembler consumes one queued batch immediately if available.
            if self.assembly_end.is_none() && self.waiting > 0 {
                self.waiting -= 1;
                self.assembly_end = Some(self.now + self.recipe.assembly_batch_ms);
            }
            debug_assert_eq!(
                self.pressed,
                self.arrivals.len() as u64
                    + self.waiting
                    + u64::from(self.assembly_end.is_some())
                    + self.delivered
            );
        }
        Ok(())
    }

    fn complete_and_arrive(&mut self) {
        if self.press_progress == self.recipe.press_batch_ms {
            self.press_progress = 0;
            self.pressed += 1;
            let arrival = self.now + self.recipe.transport_ms;
            self.arrivals.push_back(arrival);
            self.committed_end = self.committed_end.max(arrival) + self.recipe.assembly_batch_ms;
        }
        if self.assembly_end == Some(self.now) {
            self.assembly_end = None;
            self.delivered += 1;
            if self.delivered == self.batches() {
                self.completed_at = Some(self.now);
            }
        }
        while self.arrivals.front() == Some(&self.now) {
            self.arrivals.pop_front();
            self.waiting += 1;
        }
    }

    fn apply_commands(&mut self) {
        while let Some(cmd) = self.pending.front().filter(|c| c.at_ms == self.now) {
            self.powered = cmd.powered;
            self.pending.pop_front();
        }
    }

    /// Current promise, assuming no further commands. This does not advance
    /// production. In particular it cannot use the replay's future restoration.
    fn estimate(&self) -> Delivery {
        if let Some(t) = self.completed_at {
            return Delivery::At(t);
        }
        let remaining = self.batches() - self.pressed;
        if remaining == 0 {
            return Delivery::At(self.committed_end);
        }
        if !self.powered {
            return Delivery::PressPowerOff;
        }

        // FIFO recurrence F(k) = max(arrival(k), F(k-1)) + assembly.
        // The arrival times of unpressed batches form an arithmetic progression.
        // Its largest contribution is at the first or last batch.
        let a = self.recipe.assembly_batch_ms;
        let p = self.recipe.press_batch_ms;
        let first_arrival = self.now + (p - self.press_progress) + self.recipe.transport_ms;
        let input_bound = first_arrival + a + (remaining - 1) * p.max(a);
        let backlog_bound = self.committed_end + remaining * a;
        Delivery::At(input_bound.max(backlog_bound))
    }

    pub fn snapshot(&self) -> Snapshot {
        let size = self.order.batch_units;
        Snapshot {
            at_ms: self.now,
            pressing: u64::from(self.pressing()) * size,
            press_progress_ms: self.press_progress,
            press_powered: self.powered,
            pressed: self.pressed * size,
            in_transit: self.arrivals.len() as u64 * size,
            waiting: self.waiting * size,
            assembling: u64::from(self.assembly_end.is_some()) * size,
            delivered: self.delivered * size,
            delivery: self.estimate(),
        }
    }
}
