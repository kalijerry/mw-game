//! Saving and restoring the in-transit state of a [`Line`].

use super::{Line, Slot};
use crate::{ItemId, Stack};

impl Line {
    /// Snapshot in-transit slots and clock without cloning fixed segment speeds.
    pub fn capture(&self) -> LineState {
        LineState {
            whitelist: self.whitelist.clone(),
            slots: self
                .slots
                .iter()
                .map(|o| {
                    o.map(|s| SlotState {
                        item: s.stack.item,
                        count: s.stack.count,
                        elapsed: s.elapsed,
                    })
                })
                .collect(),
            now_ms: self.now_ms,
        }
    }

    /// Restore in-transit slots and clock when segment lengths match.
    pub fn restore(&mut self, s: LineState) -> Result<(), &'static str> {
        if s.slots.len() != self.segs.len() {
            return Err("segment count mismatch");
        }
        self.whitelist = s.whitelist;
        self.slots = s
            .slots
            .into_iter()
            .map(|o| {
                o.map(|st| Slot {
                    stack: Stack {
                        item: st.item,
                        count: st.count,
                    },
                    elapsed: st.elapsed,
                })
            })
            .collect();
        self.now_ms = s.now_ms;
        Ok(())
    }
}

/// Captured state of one active slot inside a [`Line`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotState {
    /// Item kind held in this slot.
    pub item: ItemId,
    /// Item count held in this slot.
    pub count: u32,
    /// Elapsed service time in this segment, in milliseconds.
    pub elapsed: u32,
}

/// Captured in-transit state and clock of a [`Line`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineState {
    /// Configured entry whitelist.
    pub whitelist: Vec<ItemId>,
    /// Per-segment slot snapshots in line order.
    pub slots: Vec<Option<SlotState>>,
    /// Simulation clock at capture time, in game milliseconds.
    pub now_ms: u64,
}
