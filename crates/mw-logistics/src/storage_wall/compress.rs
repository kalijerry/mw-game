//! Compressing barrel rules: a single internal total in base units with
//! lossless multi-tier conversion (for example nugget / ingot / block).
//!
//! Counts are whole `u64` base units. Nothing is destroyed unless the barrel's
//! overflow void upgrade is enabled, and every discarded unit is recorded in
//! [`CompressBarrel::destroyed`].

use crate::store::ItemStore;
use crate::{ItemId, Stack};
use std::collections::BTreeSet;

/// One tier in a lossless conversion ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompressTier {
    /// Item id for this form.
    pub item: ItemId,
    /// Number of base (smallest) units equivalent to one item of this tier.
    pub units: u64,
}

/// Strictly ordered, lossless conversion ladder starting at `units == 1`.
///
/// Each tier must be an exact integer multiple of the previous tier, and all
/// item ids must be distinct so conversions round-trip with no remainder loss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressLadder {
    tiers: Vec<CompressTier>,
}

impl CompressLadder {
    /// Validates and builds a conversion ladder from `(item, units)` pairs.
    ///
    /// Returns `None` if fewer than 2 tiers are provided, the first tier does
    /// not have `units == 1`, any tier is not a strict multiple of the previous
    /// one, or any item id is duplicated.
    pub fn new(raw: Vec<(ItemId, u64)>) -> Option<Self> {
        if raw.len() < 2 || raw[0].1 != 1 {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut tiers = Vec::with_capacity(raw.len());
        let mut prev_units = 0u64;
        for (item, units) in raw {
            if !seen.insert(item) || units == 0 {
                return None;
            }
            if prev_units > 0 && (units <= prev_units || units % prev_units != 0) {
                return None;
            }
            prev_units = units;
            tiers.push(CompressTier { item, units });
        }
        Some(Self { tiers })
    }

    /// Standard three-tier ladder: 1 base = `nugget`, 9 = `ingot`, 81 = `block`.
    pub fn triad(nugget: ItemId, ingot: ItemId, block: ItemId) -> Option<Self> {
        Self::new(vec![(nugget, 1), (ingot, 9), (block, 81)])
    }

    /// All tiers in ascending unit order.
    pub fn tiers(&self) -> &[CompressTier] {
        &self.tiers
    }

    /// Smallest (base) item id in this ladder.
    pub fn base_item(&self) -> ItemId {
        self.tiers[0].item
    }

    /// Base units represented by one `item`, if it belongs to this ladder.
    pub fn unit_of(&self, item: ItemId) -> Option<u64> {
        self.tiers.iter().find(|t| t.item == item).map(|t| t.units)
    }

    /// Whether `item` belongs to this ladder.
    pub fn contains(&self, item: ItemId) -> bool {
        self.unit_of(item).is_some()
    }
}

/// Accounting for one deposit into a storage unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsertOutcome {
    /// Items kept in inventory, counted in the deposited item's tier.
    pub stored: u64,
    /// Surplus items discarded by an overflow void upgrade.
    pub voided: u64,
    /// Items not accepted and left with the caller.
    pub rejected: u64,
}

/// A compressing barrel sharing one base-unit total across all tiers of a
/// [`CompressLadder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressBarrel {
    ladder: CompressLadder,
    total: u64,
    capacity: u64,
    locked: bool,
    void_overflow: bool,
    destroyed: u64,
}

impl CompressBarrel {
    /// Creates an empty compressing barrel with kind lock on and void off.
    pub fn new(ladder: CompressLadder, capacity: u64) -> Self {
        Self {
            ladder,
            total: 0,
            capacity,
            locked: true,
            void_overflow: false,
            destroyed: 0,
        }
    }

    /// Sets whether the kind lock is enabled when emptied.
    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// Sets whether surplus items of matching tiers are destroyed when full.
    pub fn with_void_overflow(mut self, enabled: bool) -> Self {
        self.void_overflow = enabled;
        self
    }

    /// Updates the kind lock setting.
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    /// Updates the overflow void upgrade setting.
    pub fn set_void_overflow(&mut self, enabled: bool) {
        self.void_overflow = enabled;
    }

    /// Whether the barrel stays locked to its ladder when empty.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Whether surplus matching items are discarded when full.
    pub fn is_void_overflow(&self) -> bool {
        self.void_overflow
    }

    /// The conversion ladder this barrel uses.
    pub fn ladder(&self) -> &CompressLadder {
        &self.ladder
    }

    /// Current stock measured in base units.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Maximum stock measured in base units.
    pub fn capacity(&self) -> u64 {
        self.capacity
    }

    /// Free capacity remaining measured in base units.
    pub fn room_units(&self) -> u64 {
        self.capacity.saturating_sub(self.total)
    }

    /// Total base units discarded by the overflow void upgrade so far.
    pub fn destroyed(&self) -> u64 {
        self.destroyed
    }

    pub(super) fn restore_destroyed(&mut self, destroyed: u64) {
        self.destroyed = destroyed;
    }

    /// Whole items of `item` currently available to extract.
    pub fn available_of(&self, item: ItemId) -> u64 {
        self.ladder
            .unit_of(item)
            .map_or(0, |unit| self.total / unit)
    }

    /// Whole items currently visible at every tier of the ladder.
    pub fn shown(&self) -> Vec<(ItemId, u64)> {
        self.ladder
            .tiers
            .iter()
            .map(|t| (t.item, self.total / t.units))
            .collect()
    }

    /// Whole items of `item` that can still be stored without voiding.
    pub fn room_for(&self, item: ItemId) -> u64 {
        self.ladder
            .unit_of(item)
            .map_or(0, |unit| self.room_units() / unit)
    }

    /// Inserts `count` items of `item`. Foreign items are always rejected.
    ///
    /// When `void_overflow` is enabled, any matching surplus that does not fit
    /// is discarded and added to [`Self::destroyed`] (in base units) without
    /// reducing existing stock.
    pub fn insert(&mut self, item: ItemId, count: u64) -> InsertOutcome {
        let Some(unit) = self.ladder.unit_of(item) else {
            return InsertOutcome {
                stored: 0,
                voided: 0,
                rejected: count,
            };
        };
        let fit = (self.room_units() / unit).min(count);
        self.total = self.total.saturating_add(fit.saturating_mul(unit));
        let left = count - fit;
        if self.void_overflow {
            self.destroyed = self.destroyed.saturating_add(left.saturating_mul(unit));
            InsertOutcome {
                stored: fit,
                voided: left,
                rejected: 0,
            }
        } else {
            InsertOutcome {
                stored: fit,
                voided: 0,
                rejected: left,
            }
        }
    }

    /// Extracts up to `max` whole items of `item`, returning how many were taken.
    pub fn extract(&mut self, item: ItemId, max: u64) -> u64 {
        let Some(unit) = self.ladder.unit_of(item) else {
            return 0;
        };
        let taken = max.min(self.total / unit);
        self.total -= taken * unit;
        taken
    }
}

impl ItemStore for CompressBarrel {
    fn give(&mut self, stack: Stack) -> u32 {
        let out = self.insert(stack.item, u64::from(stack.count));
        (out.stored + out.voided).min(u64::from(u32::MAX)) as u32
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let item = self
            .ladder
            .tiers
            .iter()
            .find(|t| filter(t.item) && self.total >= t.units)?
            .item;
        let count = self.extract(item, u64::from(max));
        (count > 0).then_some(Stack {
            item,
            count: count.min(u64::from(u32::MAX)) as u32,
        })
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let tier = self
            .ladder
            .tiers
            .iter()
            .find(|t| filter(t.item) && self.total >= t.units)?;
        let count = (self.total / tier.units).min(u64::from(u32::MAX)) as u32;
        (count > 0).then_some(Stack {
            item: tier.item,
            count,
        })
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        self.ladder
            .unit_of(item)
            .map(|unit| (self.total / unit).min(u64::from(u32::MAX)) as u32)
    }

    fn fill_level(&self) -> Option<(u32, u32)> {
        Some((
            self.total.min(u64::from(u32::MAX)) as u32,
            self.capacity.min(u64::from(u32::MAX)) as u32,
        ))
    }
}
