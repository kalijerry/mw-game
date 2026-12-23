//! Passing time in a run where nothing arrives anywhere: an empty one, or one whose
//! cargo is all between two segment ends. Costs one look at the source instead of a
//! full round over every line and fork, and nothing at all while the root line is taken:
//! then the run is still until its next packet arrives somewhere.

use super::fork::{lock, Ref};
use super::TreeLink;
use crate::belt::Line;
use crate::net_tree::{End, Start};
use crate::store::Nothing;
use crate::supply::SupplyWatch;

/// The source as an empty root line sees it.
#[derive(Default)]
pub(super) struct Supply {
    watch: Option<SupplyWatch>,
    /// The source was asked for a watch and has none.
    mute: bool,
    /// Count from before the pull that came back empty, while the run rests on it.
    seen: Option<u64>,
    /// Count when the watch was handed out.
    known: u64,
}

impl Supply {
    pub(super) fn count(&self) -> Option<u64> {
        self.watch.as_ref().map(SupplyWatch::count)
    }

    /// Whether a run resting on an empty source has to look again.
    fn moved(&self) -> bool {
        self.seen.is_some() && self.seen != self.count()
    }

    /// [`Self::moved`], ready for the next pull. Any change since the watch was handed
    /// out drops it, resting or not: the source may have been replaced as a whole, and
    /// the old count would never move again.
    pub(super) fn changed(&mut self) -> bool {
        let moved = self.moved();
        if self.count().is_some_and(|c| c != self.known) {
            (self.watch, self.seen) = (None, None);
        }
        moved
    }
}

impl TreeLink {
    /// Whether another round at the same instant would find nothing to do: no packet
    /// waits, and the root line is taken or its source, whose count was `stock` before
    /// it was asked, got nothing new since.
    pub(super) fn settled(&self, stock: Option<u64>) -> bool {
        #[cfg(test)]
        if self.in_full {
            return false;
        }
        let Some(root) = self.segs.iter().position(|s| s.from == Start::Root) else {
            return false;
        };
        let root = &self.lines[root];
        let asked = root.limit.is_none() && stock.is_some() && stock == self.supply.count();
        (self.pump.is_some() || !root.entry_free() || asked)
            && self.lines.iter().all(|l| l.quiet_for(0))
            && self.forks.iter().all(|f| lock(&f.1).held.is_none())
    }

    /// Whether the root line, which just failed to pull, can wait for new stock.
    /// `before` is the count from before that pull.
    fn rests_on_source(&mut self, root: usize, before: Option<u64>) -> bool {
        // A filter or a limiter can be loosened at any time.
        if self.lines[root].limit.is_some() || !self.lines[root].whitelist.is_empty() {
            return false;
        }
        if before.is_none() && !self.supply.mute {
            // Too late for this pull; the next one knows what to compare with.
            let source = self.source.read().unwrap_or_else(|e| e.into_inner());
            self.supply.watch = source.supply_watch();
            self.supply.mute = self.supply.watch.is_none();
            self.supply.known = self.supply.count().unwrap_or(0);
        }
        self.supply.seen = before;
        before.is_some()
    }

    /// How long nothing can move and no store is asked for anything, whatever happens
    /// outside: the root line does not pull or waits for new stock, no fork holds a packet and no packet waits.
    /// Zero when something may move at the next call.
    pub(super) fn still_point(&mut self, before: Option<u64>) -> u64 {
        #[cfg(test)]
        if self.in_full {
            return 0;
        }
        let Some(root) = self.segs.iter().position(|s| s.from == Start::Root) else {
            return 0;
        };
        let quiet = |l: &Line| l.now_ms() == self.now_ms && l.quiet_for(0);
        self.supply.seen = None;
        if !self.lines.iter().all(quiet) || self.forks.iter().any(|f| lock(&f.1).held.is_some()) {
            return 0;
        }
        let pulls = self.pump.is_none() && self.lines[root].entry_free();
        if pulls && !self.rests_on_source(root, before) {
            return 0;
        }
        let next = self.lines.iter().filter_map(Line::next_event_ms).min();
        next.unwrap_or(u64::MAX)
    }

    /// Until when a set may pass over this run, as long as [`Self::restocked`] says no.
    /// Zero for one that must be visited every time; a pump counts as such.
    pub(crate) fn rests_until(&self) -> u64 {
        if self.pump.is_some() {
            0
        } else {
            self.still_until
        }
    }

    pub(crate) fn restocked(&self) -> bool {
        self.supply.moved()
    }

    /// The clock of a still run that was passed over until `now`.
    pub(crate) fn catch_up(&mut self, now: u64) {
        self.now_ms = self.now_ms.max(now);
    }

    /// Ends stillness, bringing the lines up to the clock. Says whether the run was still.
    /// Whoever changes cargo or the pump calls this first.
    pub(super) fn rouse(&mut self) -> bool {
        if self.still_until == 0 {
            return false;
        }
        self.still_until = 0;
        for line in &mut self.lines {
            line.coast(self.now_ms - line.now_ms());
        }
        true
    }

    /// Goes to `now` if no packet moves until then, and says whether it did. On
    /// `false` the caller goes the long way; a packet that entered the root line
    /// here would have entered it there, at the same time.
    pub(super) fn coast_to(&mut self, now: u64) -> bool {
        #[cfg(test)]
        if self.in_full {
            return false;
        }
        let dt = now.saturating_sub(self.now_ms);
        let quiet = |l: &Line| l.now_ms() == self.now_ms && l.quiet_for(dt);
        if !self.lines.iter().all(quiet) || self.forks.iter().any(|f| lock(&f.1).held.is_some()) {
            return false;
        }
        // A hand-built tree without a root line has no source to look at.
        let Some(root) = self.segs.iter().position(|s| s.from == Start::Root) else {
            return false;
        };
        if self.pump.is_none() && self.lines[root].entry_free() {
            let mut src = Ref(self.source.clone());
            let target = match (self.lines[root].limit, self.segs[root].to) {
                (Some(_), End::Target(_)) => Some(self.segs[root].sink),
                _ => None,
            };
            match target {
                Some(k) => {
                    let dst = Ref(self.targets[k].clone());
                    self.lines[root].pull(&mut src, &dst);
                }
                None => self.lines[root].pull(&mut src, &Nothing),
            }
            if !self.lines[root].entry_free() {
                return false;
            }
        }
        for line in &mut self.lines {
            line.coast(dt);
        }
        self.now_ms += dt;
        true
    }
}

#[cfg(test)]
mod tests;
