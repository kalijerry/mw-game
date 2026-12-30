//! Snapshot records and invariant validation for bulk storage wall slots.

use super::compress::{CompressBarrel, CompressLadder};
use super::unit::WallUnit;
use super::StorageWall;
use crate::logistics_bulk_barrels::{Barrel, BASE_CAPACITY, EXPANDER_ITEMS, MAX_EXPANDERS};
use crate::{Cell, ItemId};

/// Maximum number of slots accepted in a single wall snapshot.
pub const MAX_WALL_SLOTS: usize = 4_096;
/// Maximum number of tiers accepted in a single compression ladder.
pub const MAX_LADDER_TIERS: usize = 8;
/// Maximum UTF-8 byte length accepted for a bulk barrel label.
pub const MAX_LABEL_BYTES: usize = 64;

/// Validation or binary decoding error for a bulk storage wall snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallCodecError {
    Empty,
    UnsupportedVersion(u8),
    Truncated,
    TrailingBytes(usize),
    InvalidCoord,
    InvalidUnitTag(u8),
    InvalidFlags(u8),
    InvalidRange(i32),
    TooManySlots(usize),
    TooManyTiers(usize),
    InvalidLadder,
    OverCapacity,
    TooManyExpanders(u8),
    CountWithoutKind,
    VoidWithoutKind,
    VoidKindMismatch,
    LabelTooLong(usize),
    InvalidUtf8,
    DuplicateCell(Cell),
    UnsortedCells,
    OutOfRange(Cell),
}

/// Plain snapshot of one single-kind bulk barrel inside a storage wall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkSlotRecord {
    pub kind: Option<ItemId>,
    pub count: u32,
    pub expanders: u8,
    pub lock_open: bool,
    pub void_confirmed: Option<ItemId>,
    pub label: Option<String>,
    pub destroyed: u64,
}

impl BulkSlotRecord {
    /// Captures the current state of `barrel`.
    pub fn from_barrel(barrel: &Barrel) -> Self {
        Self {
            kind: barrel.kind(),
            count: barrel.count(),
            expanders: barrel.expanders(),
            lock_open: barrel.lock_open(),
            void_confirmed: barrel.void_kit.confirmed(),
            label: barrel.label.clone(),
            destroyed: barrel.destroyed(),
        }
    }

    /// Capacity implied by `expanders`.
    pub fn capacity(&self) -> u32 {
        BASE_CAPACITY + EXPANDER_ITEMS * u32::from(self.expanders)
    }

    /// Checks all barrel invariants without mutating state.
    pub fn validate(&self) -> Result<(), WallCodecError> {
        if self.expanders > MAX_EXPANDERS {
            return Err(WallCodecError::TooManyExpanders(self.expanders));
        }
        if self.kind.is_none() && self.count > 0 {
            return Err(WallCodecError::CountWithoutKind);
        }
        if self.count > self.capacity() {
            return Err(WallCodecError::OverCapacity);
        }
        if let Some(void_kind) = self.void_confirmed {
            match self.kind {
                None => return Err(WallCodecError::VoidWithoutKind),
                Some(k) if k != void_kind => return Err(WallCodecError::VoidKindMismatch),
                Some(_) => {}
            }
        }
        if let Some(label) = &self.label {
            if label.len() > MAX_LABEL_BYTES {
                return Err(WallCodecError::LabelTooLong(label.len()));
            }
        }
        Ok(())
    }
}

/// Plain snapshot of one compressing barrel inside a storage wall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressSlotRecord {
    pub ladder: CompressLadder,
    pub total: u64,
    pub capacity: u64,
    pub locked: bool,
    pub void_overflow: bool,
    pub destroyed: u64,
}

impl CompressSlotRecord {
    /// Captures the current state of `barrel`.
    pub fn from_barrel(barrel: &CompressBarrel) -> Self {
        Self {
            ladder: barrel.ladder().clone(),
            total: barrel.total(),
            capacity: barrel.capacity(),
            locked: barrel.is_locked(),
            void_overflow: barrel.is_void_overflow(),
            destroyed: barrel.destroyed(),
        }
    }

    /// Checks ladder size and capacity invariants.
    pub fn validate(&self) -> Result<(), WallCodecError> {
        let tier_count = self.ladder.tiers().len();
        if tier_count > MAX_LADDER_TIERS {
            return Err(WallCodecError::TooManyTiers(tier_count));
        }
        if self.total > self.capacity {
            return Err(WallCodecError::OverCapacity);
        }
        Ok(())
    }

    /// Rebuilds a [`CompressBarrel`] preserving stock, settings, and void count.
    pub fn to_barrel(&self) -> Result<CompressBarrel, WallCodecError> {
        self.validate()?;
        let mut barrel = CompressBarrel::new(self.ladder.clone(), self.capacity)
            .with_locked(self.locked)
            .with_void_overflow(self.void_overflow);
        if self.total > 0 {
            barrel.insert(self.ladder.base_item(), self.total);
        }
        barrel.restore_destroyed(self.destroyed);
        Ok(barrel)
    }
}

/// Plain snapshot of one storage unit connected to a [`StorageWall`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallSlotRecord {
    Bulk(BulkSlotRecord),
    Compress(CompressSlotRecord),
}

impl WallSlotRecord {
    /// Captures the current state of `unit`.
    pub fn from_unit(unit: &WallUnit) -> Self {
        match unit {
            WallUnit::Bulk(b) => Self::Bulk(BulkSlotRecord::from_barrel(b)),
            WallUnit::Compress(c) => Self::Compress(CompressSlotRecord::from_barrel(c)),
        }
    }

    /// Validates the inner slot record.
    pub fn validate(&self) -> Result<(), WallCodecError> {
        match self {
            Self::Bulk(b) => b.validate(),
            Self::Compress(c) => c.validate(),
        }
    }
}

/// Complete, order-stable snapshot of a [`StorageWall`] controller and its slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallSnapshot {
    pub origin: Cell,
    pub range: i32,
    pub slots: Vec<(Cell, WallSlotRecord)>,
}

impl WallSnapshot {
    /// Captures a snapshot from a live [`StorageWall`] in ascending cell order.
    pub fn from_wall(wall: &StorageWall) -> Self {
        let slots = wall
            .members()
            .map(|(&cell, unit)| (cell, WallSlotRecord::from_unit(unit)))
            .collect();
        Self {
            origin: wall.origin(),
            range: wall.range(),
            slots,
        }
    }

    /// Validates range, slot ordering, uniqueness, reach, and each slot record.
    pub fn validate(&self) -> Result<(), WallCodecError> {
        if self.range < 0 {
            return Err(WallCodecError::InvalidRange(self.range));
        }
        if self.slots.len() > MAX_WALL_SLOTS {
            return Err(WallCodecError::TooManySlots(self.slots.len()));
        }
        let max_dist = self.range as u64;
        let mut prev: Option<Cell> = None;
        for (cell, slot) in &self.slots {
            if let Some(p) = prev {
                if *cell == p {
                    return Err(WallCodecError::DuplicateCell(*cell));
                }
                if *cell < p {
                    return Err(WallCodecError::UnsortedCells);
                }
            }
            if !in_reach(self.origin, *cell, max_dist) {
                return Err(WallCodecError::OutOfRange(*cell));
            }
            slot.validate()?;
            prev = Some(*cell);
        }
        Ok(())
    }
}

fn in_reach(origin: Cell, cell: Cell, max_dist: u64) -> bool {
    (0..3).all(|i| cell[i].abs_diff(origin[i]) <= max_dist)
}
