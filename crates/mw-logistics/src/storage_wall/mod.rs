//! Bulk storage wall rules: unified controller indexing adjacent bulk and
//! compressing barrels, one-click deposit of matching inventory stacks, and
//! two-pass overflow void handling so free space is filled before discarding.

mod codec;
mod compress;
mod snapshot;
mod unit;

pub use codec::{
    decode_compress_ladder, decode_wall_snapshot, encode_compress_ladder, encode_wall_snapshot,
    WALL_CODEC_VERSION,
};
pub use compress::{CompressBarrel, CompressLadder, CompressTier, InsertOutcome};
pub use snapshot::{
    BulkSlotRecord, CompressSlotRecord, WallCodecError, WallSlotRecord, WallSnapshot,
    MAX_LABEL_BYTES, MAX_LADDER_TIERS, MAX_WALL_SLOTS,
};
pub use unit::WallUnit;

use crate::logistics_drawers::HUB_RANGE;
use crate::store::ItemStore;
use crate::{Cell, ItemId, Stack};
use mw_coord::coord;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Why a storage wall operation was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallError {
    /// The unit is outside the controller's Chebyshev reach.
    OutOfRange,
    /// A unit is already connected at that cell.
    AlreadyConnected,
}

/// Result of a one-click deposit from a player inventory into a [`StorageWall`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepositReport {
    /// Stacks actually stored into connected units.
    pub stored: Vec<Stack>,
    /// Surplus stacks discarded by overflow void upgrades.
    pub voided: Vec<Stack>,
    /// Stacks left in the caller's inventory (unmatched or no room).
    pub remaining: Vec<Stack>,
}

fn push_stack(list: &mut Vec<Stack>, item: ItemId, count: u64) {
    if count == 0 {
        return;
    }
    let n = count.min(u64::from(u32::MAX)) as u32;
    if let Some(existing) = list.iter_mut().find(|s| s.item == item) {
        existing.count = existing.count.saturating_add(n);
    } else {
        list.push(Stack { item, count: n });
    }
}

/// Storage wall controller cabinet: indexes connected bulk/compressing units
/// around an origin cell and serves unified deposits and extractions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageWall {
    origin: Cell,
    range: i32,
    units: BTreeMap<Cell, WallUnit>,
}

impl StorageWall {
    /// Creates an empty controller standing at `origin` with default [`HUB_RANGE`].
    pub fn new(origin: Cell) -> Self {
        Self {
            origin,
            range: HUB_RANGE,
            units: BTreeMap::new(),
        }
    }

    /// Sets the maximum Chebyshev reach from `origin` in cells.
    pub fn with_range(mut self, range: i32) -> Self {
        self.range = range.max(0);
        self
    }

    /// Controller origin cell.
    pub fn origin(&self) -> Cell {
        self.origin
    }

    /// Maximum Chebyshev reach from `origin`.
    pub fn range(&self) -> i32 {
        self.range
    }

    /// Number of connected storage units.
    pub fn len(&self) -> usize {
        self.units.len()
    }

    /// Whether no storage units are connected.
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// Iterates over connected units in deterministic cell order.
    pub fn members(&self) -> impl Iterator<Item = (&Cell, &WallUnit)> {
        self.units.iter()
    }

    /// Returns a shared reference to the unit at `cell`.
    pub fn get(&self, cell: &Cell) -> Option<&WallUnit> {
        self.units.get(cell)
    }

    /// Returns a mutable reference to the unit at `cell`.
    pub fn get_mut(&mut self, cell: &Cell) -> Option<&mut WallUnit> {
        self.units.get_mut(cell)
    }

    fn in_range(&self, cell: Cell) -> bool {
        (0..3).all(|i| (cell[i] - self.origin[i]).abs() <= coord(self.range))
    }

    /// Explicitly connects a storage unit at `cell`.
    pub fn connect(&mut self, cell: Cell, unit: WallUnit) -> Result<(), WallError> {
        if !self.in_range(cell) {
            return Err(WallError::OutOfRange);
        }
        if self.units.contains_key(&cell) {
            return Err(WallError::AlreadyConnected);
        }
        self.units.insert(cell, unit);
        Ok(())
    }

    /// Breadth-first indexes all face-adjacent units reachable from `origin`
    /// within `self.range` in `world`. Clones discovered units into the wall
    /// and returns the number of indexed units.
    pub fn index_adjacent(&mut self, world: &BTreeMap<Cell, WallUnit>) -> usize {
        self.units.clear();
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::new();
        seen.insert(self.origin);
        queue.push_back(self.origin);
        while let Some(c) = queue.pop_front() {
            for (axis, d) in (0..3).flat_map(|a| [(a, -1i32), (a, 1i32)]) {
                let mut n = c;
                n[axis] += coord(d);
                if seen.contains(&n) || !self.in_range(n) {
                    continue;
                }
                if let Some(unit) = world.get(&n) {
                    seen.insert(n);
                    self.units.insert(n, unit.clone());
                    queue.push_back(n);
                }
            }
        }
        self.units.len()
    }

    /// Total whole items of `item` available across all connected units.
    pub fn total_available(&self, item: ItemId) -> u64 {
        self.units.values().map(|u| u.available_of(item)).sum()
    }

    /// Deposits `count` items of `item` into matching units.
    ///
    /// Pass 1 fills free room in all matching units without voiding.
    /// Pass 2 discards any remaining surplus through the first matching unit
    /// with overflow void enabled.
    pub fn deposit_matching(&mut self, item: ItemId, count: u64) -> InsertOutcome {
        let mut left = count;
        let mut stored = 0u64;
        for unit in self.units.values_mut() {
            if left == 0 {
                break;
            }
            if unit.matches(item) {
                let put = unit.insert_no_void(item, left);
                stored += put;
                left -= put;
            }
        }
        let mut voided = 0u64;
        if left > 0 {
            if let Some(unit) = self.units.values_mut().find(|u| u.voids(item)) {
                let out = unit.insert_allowing_void(item, left);
                stored += out.stored;
                voided += out.voided;
                left = out.rejected;
            }
        }
        InsertOutcome {
            stored,
            voided,
            rejected: left,
        }
    }

    /// One-click deposit: moves every matching stack from `inventory` into
    /// connected units, returning exact `stored`, `voided`, and `remaining`.
    pub fn deposit_inventory(&mut self, inventory: &[Stack]) -> DepositReport {
        let mut report = DepositReport::default();
        for &stack in inventory {
            let out = self.deposit_matching(stack.item, u64::from(stack.count));
            push_stack(&mut report.stored, stack.item, out.stored);
            push_stack(&mut report.voided, stack.item, out.voided);
            push_stack(&mut report.remaining, stack.item, out.rejected);
        }
        report
    }

    /// Extracts up to `max` whole items of `item` across connected units.
    pub fn extract_item(&mut self, item: ItemId, max: u64) -> u64 {
        let mut left = max;
        for unit in self.units.values_mut() {
            if left == 0 {
                break;
            }
            if unit.matches(item) {
                left -= unit.extract(item, left);
            }
        }
        max - left
    }
}

impl ItemStore for StorageWall {
    fn give(&mut self, stack: Stack) -> u32 {
        let out = self.deposit_matching(stack.item, u64::from(stack.count));
        (out.stored + out.voided).min(u64::from(u32::MAX)) as u32
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        for unit in self.units.values_mut() {
            let taken = match unit {
                WallUnit::Bulk(b) => b.take(max, filter),
                WallUnit::Compress(c) => c.take(max, filter),
            };
            if taken.is_some() {
                return taken;
            }
        }
        None
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.units.values().find_map(|unit| match unit {
            WallUnit::Bulk(b) => b.peek(filter),
            WallUnit::Compress(c) => c.peek(filter),
        })
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        Some(self.total_available(item).min(u64::from(u32::MAX)) as u32)
    }
}
