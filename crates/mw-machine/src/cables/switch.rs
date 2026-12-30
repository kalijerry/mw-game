//! Line switches: an ordinary cable block that can be opened. An open switch keeps its
//! node but has no links, so the grid splits there; closing it joins the two sides again.
//! The open state is kept by position and survives a chunk unload.

use super::skeleton::chunk_span;
use super::CableMap;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Switches {
    kinds: BTreeSet<BlockId>,
    /// Kinds that also trip on a lasting shortage.
    breakers: BTreeSet<BlockId>,
    at: BTreeMap<BlockPos, BlockId>,
    /// Consecutive short seconds of closed breakers, only where above zero.
    pub(super) short: BTreeMap<BlockPos, u8>,
    open: BTreeSet<BlockPos>,
}

impl Switches {
    pub(super) fn is_open(&self, pos: BlockPos) -> bool {
        self.open.contains(&pos)
    }

    /// Move the hand-set state from one position to another. Returns whether there was any.
    pub(super) fn carry(&mut self, from: BlockPos, to: Option<BlockPos>) -> bool {
        let open = self.open.remove(&from);
        self.open.extend(to.filter(|_| open));
        open
    }

    pub(super) fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Track one block change. Returns whether a switch appeared or went away.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        if self.kinds.contains(&block) {
            self.at.insert(pos, block).is_none()
        } else {
            self.open.remove(&pos);
            self.short.remove(&pos);
            self.at.remove(&pos).is_some()
        }
    }

    /// Make the switches recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(p, _)| p)
            .chain(self.open.range(chunk_span(c)))
            .copied()
            .filter(|p| p.chunk() == c)
            .collect();
        let has = chunk.palette().iter().any(|b| self.kinds.contains(b));
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let mut found = BTreeMap::new();
        if has {
            chunk.for_each_matching(
                |b| self.kinds.contains(&b),
                |l, b| {
                    found.insert(origin.offset([l.x.into(), l.y.into(), l.z.into()]), b);
                },
            );
        }
        let stale: Vec<BlockPos> = stale
            .into_iter()
            .filter(|p| !found.contains_key(p))
            .collect();
        let mut changed = !stale.is_empty();
        for p in stale {
            self.at.remove(&p);
            self.open.remove(&p);
            self.short.remove(&p);
        }
        for (p, b) in found {
            changed |= self.at.insert(p, b).is_none();
        }
        changed
    }
}

impl CableMap {
    /// Register a block as a line switch. It must also be registered as a cable.
    pub fn register_switch(&mut self, block: BlockId) {
        self.layout = None;
        self.switches.kinds.insert(block);
    }

    /// Register a line switch that also trips on a lasting shortage.
    pub fn register_breaker(&mut self, block: BlockId) {
        self.register_switch(block);
        self.switches.breakers.insert(block);
    }

    pub(crate) fn has_breakers(&self) -> bool {
        !self.switches.breakers.is_empty()
    }

    /// Closed breakers in position order.
    pub(crate) fn closed_breakers(&self) -> Vec<BlockPos> {
        let s = &self.switches;
        s.at.iter()
            .filter(|(p, b)| s.breakers.contains(b) && !s.open.contains(p))
            .map(|(p, _)| *p)
            .collect()
    }

    pub(crate) fn short_seconds(&self, pos: BlockPos) -> u8 {
        self.switches.short.get(&pos).copied().unwrap_or(0)
    }

    /// Note how long the grid at a breaker has been short; zero forgets it.
    pub(crate) fn set_short_seconds(&mut self, pos: BlockPos, n: u8) {
        if n == 0 {
            self.switches.short.remove(&pos);
        } else {
            self.switches.short.insert(pos, n);
        }
    }

    /// Counting breakers, for saving.
    pub(crate) fn counting_breakers(&self) -> impl Iterator<Item = (BlockPos, u8)> + '_ {
        self.switches.short.iter().map(|(p, n)| (*p, *n))
    }

    /// Whether a line switch stands at `pos`.
    pub fn is_switch_at(&self, pos: BlockPos) -> bool {
        self.switches.at.contains_key(&pos)
    }

    /// Whether the switch at `pos` opens by itself on a lasting shortage.
    pub fn is_breaker_at(&self, pos: BlockPos) -> bool {
        let at = self.switches.at.get(&pos);
        at.is_some_and(|b| self.switches.breakers.contains(b))
    }

    /// Whether the switch at `pos` is open.
    pub fn switch_open(&self, pos: BlockPos) -> bool {
        self.switches.is_open(pos)
    }

    /// Flip the switch at `pos`; returns whether it is open now, `None` with no switch there.
    pub(crate) fn toggle_switch(&mut self, pos: BlockPos) -> Option<bool> {
        if !self.switches.at.contains_key(&pos) {
            return None;
        }
        self.layout = None;
        self.switches.short.remove(&pos);
        let open = !self.switches.open.remove(&pos);
        if open {
            self.switches.open.insert(pos);
        }
        Some(open)
    }

    /// The hand-set state of a switch or valve moves with its block to `to`.
    pub(crate) fn move_settings(&mut self, from: BlockPos, to: BlockPos) {
        let moved = self.switches.carry(from, Some(to)) | self.diodes.carry(from, Some(to));
        if moved {
            self.layout = None;
        }
    }

    /// Positions with a hand-set state.
    pub(crate) fn settings(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.open_switches()
            .into_iter()
            .chain(self.flipped_diodes())
    }

    pub(crate) fn has_settings(&self, pos: BlockPos) -> bool {
        self.switch_open(pos) || self.diode_flipped(pos)
    }

    pub(crate) fn forget_settings(&mut self, pos: BlockPos) {
        if self.switches.carry(pos, None) | self.diodes.carry(pos, None) {
            self.layout = None;
        }
    }

    /// Open switches in position order, for saving.
    pub fn open_switches(&self) -> Vec<BlockPos> {
        self.switches.open.iter().copied().collect()
    }

    pub(crate) fn restore_open_switch(&mut self, pos: BlockPos) {
        self.layout = None;
        self.switches.open.insert(pos);
    }
}
