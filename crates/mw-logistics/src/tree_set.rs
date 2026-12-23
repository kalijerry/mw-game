//! Many branching runs as one grid client (design: networks-from-blocks, step 6.3).
//!
//! The same idea as [`crate::links`]: the world driver holds one [`SharedTrees`] for good, and
//! whoever rebuilds the runs swaps the [`TreeLink`]s inside with [`TreeSet::replace`]. Cargo in
//! the retired links comes back with them.

use crate::client::Shared;
use crate::grid::MotorPort;
use crate::supply;
use crate::tree_link::{TreeLink, TreeState};
use mw_power::{LoadReq, Power as Watts, PowerClient};

/// The branching runs that run now, in a fixed order.
///
/// Most runs are still most of the time: their next packet is on its way, or they are empty
/// and wait for their source. The set remembers until when and passes over them, so one call
/// costs a glance per run. The clock of a run that was passed over lags behind the set's.
#[derive(Default)]
pub struct TreeSet {
    items: Vec<TreeLink>,
    /// Per run, until when it can be passed over. Zero: visit it every time.
    still: Vec<u64>,
    /// The earliest of `still`.
    first: u64,
    /// Time of the last call.
    clock: u64,
    /// [`supply::epoch`] at which no resting run had heard from its source.
    epoch: u64,
    /// Whether any run currently has a pump.
    has_pump: bool,
}

impl TreeSet {
    /// The runs, to look at. Use [`Self::capture`] for the state of one.
    pub fn items(&self) -> &[TreeLink] {
        &self.items
    }

    /// The runs, to change. All of them are visited at the next call.
    pub fn items_mut(&mut self) -> &mut [TreeLink] {
        self.wake();
        self.has_pump = true;
        &mut self.items
    }

    /// The motor port of run `i`. Moving it to another grid node wakes nothing.
    pub fn motor_mut(&mut self, i: usize) -> Option<&mut MotorPort> {
        self.items.get_mut(i)?.motor_mut()
    }

    /// State of run `i` at the time of the last call.
    pub fn capture(&self, i: usize) -> TreeState {
        let now = if self.still[i] > 0 { self.clock } else { 0 };
        self.items[i].capture_at(now)
    }

    /// Swaps in new links and hands back the old ones, with their cargo.
    pub fn replace(&mut self, items: Vec<TreeLink>) -> Vec<TreeLink> {
        self.wake();
        self.still = vec![0; items.len()];
        self.first = 0;
        self.has_pump = items.iter().any(TreeLink::has_pump);
        std::mem::replace(&mut self.items, items)
    }

    fn wake(&mut self) {
        for (link, still) in self.items.iter_mut().zip(&mut self.still) {
            if std::mem::take(still) > 0 {
                link.catch_up(self.clock);
            }
        }
        self.first = 0;
    }

    /// Visits, in order, every run that could do anything at `now`.
    fn pass(&mut self, now: u64, mut visit: impl FnMut(&mut TreeLink)) {
        let epoch = supply::epoch();
        if now >= self.first || epoch != self.epoch {
            self.first = u64::MAX;
            for (link, still) in self.items.iter_mut().zip(&mut self.still) {
                // A run visited earlier in this pass may have filled this one's source.
                let quiet = now < *still && (supply::epoch() == self.epoch || !link.restocked());
                if !quiet {
                    if *still > 0 {
                        link.catch_up(self.clock);
                    }
                    visit(link);
                    *still = link.rests_until();
                }
                self.first = self.first.min(*still);
            }
            self.epoch = epoch;
        }
        self.clock = self.clock.max(now);
    }
}

impl PowerClient for TreeSet {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        // Only a pump asks for power, and a run with a pump is never passed over.
        if !self.has_pump {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (l, &s) in self.items.iter().zip(&self.still) {
            if s == 0 && l.has_pump() {
                out.extend(l.requests(now_ms));
            }
        }
        out
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let events = self.items.iter().zip(&self.still).map(|(l, &still)| {
            if still > 0 {
                still
            } else {
                l.next_event_ms(now_ms).unwrap_or(u64::MAX)
            }
        });
        let next = events.filter(|&t| t > now_ms).min();
        next.filter(|&t| t < u64::MAX)
    }

    fn deliver(&mut self, now_ms: u64) {
        self.pass(now_ms, |l| l.deliver(now_ms));
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        let mut at = 0;
        self.pass(now_ms, |l| {
            let n = l.requests(now_ms).len();
            l.step(now_ms, &granted[at..at + n]);
            at += n;
        });
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

/// The handle the driver holds. The rebuilder keeps a clone of the inner `Shared<TreeSet>`.
pub struct SharedTrees(pub Shared<TreeSet>);

impl PowerClient for SharedTrees {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_event_ms(now_ms)
    }

    fn deliver(&mut self, now_ms: u64) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .deliver(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(now_ms, granted);
    }

    fn supports_parallel_window(&self) -> bool {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .supports_parallel_window()
    }
}
