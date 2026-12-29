//! Unified wrapper over a bulk barrel or compressing barrel managed by a
//! [`crate::storage_wall::StorageWall`].

use super::compress::{CompressBarrel, InsertOutcome};
use crate::logistics_bulk_barrels::Barrel;
use crate::ItemId;

/// One storage unit managed by a [`crate::storage_wall::StorageWall`] controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallUnit {
    /// A single-kind bulk barrel (supports expanders, lock, overflow void).
    Bulk(Barrel),
    /// A multi-tier compressing barrel (e.g. nugget / ingot / block).
    Compress(CompressBarrel),
}

impl WallUnit {
    /// Whether this unit already matches `item` (does not claim empty unlocked barrels).
    pub fn matches(&self, item: ItemId) -> bool {
        match self {
            Self::Bulk(b) => b.kind() == Some(item),
            Self::Compress(c) => c.ladder().contains(item),
        }
    }

    /// Whether this unit accepts voiding surplus of `item`.
    pub fn voids(&self, item: ItemId) -> bool {
        match self {
            Self::Bulk(b) => b.void_kit.confirmed() == Some(item),
            Self::Compress(c) => c.is_void_overflow() && c.ladder().contains(item),
        }
    }

    /// Whole items of `item` currently stored and extractable.
    pub fn available_of(&self, item: ItemId) -> u64 {
        match self {
            Self::Bulk(b) if b.kind() == Some(item) => u64::from(b.count()),
            Self::Bulk(_) => 0,
            Self::Compress(c) => c.available_of(item),
        }
    }

    /// Whole items of `item` that fit without voiding.
    pub fn room_for(&self, item: ItemId) -> u64 {
        match self {
            Self::Bulk(b) => u64::from(b.room_for(item)),
            Self::Compress(c) => c.room_for(item),
        }
    }

    /// Stores up to available free room without triggering overflow void.
    pub fn insert_no_void(&mut self, item: ItemId, count: u64) -> u64 {
        let take = count.min(self.room_for(item));
        if take == 0 {
            return 0;
        }
        match self {
            Self::Bulk(b) => {
                let n = take.min(u64::from(u32::MAX)) as u32;
                u64::from(b.insert(item, n))
            }
            Self::Compress(c) => c.insert(item, take).stored,
        }
    }

    /// Inserts `count` items of `item`, allowing overflow void if enabled.
    pub fn insert_allowing_void(&mut self, item: ItemId, count: u64) -> InsertOutcome {
        match self {
            Self::Bulk(b) => {
                let before = b.destroyed();
                let n = count.min(u64::from(u32::MAX)) as u32;
                let consumed = u64::from(b.insert(item, n));
                let voided = b.destroyed().saturating_sub(before);
                let stored = consumed.saturating_sub(voided);
                InsertOutcome {
                    stored,
                    voided,
                    rejected: count.saturating_sub(consumed),
                }
            }
            Self::Compress(c) => c.insert(item, count),
        }
    }

    /// Extracts up to `max` whole items of `item`.
    pub fn extract(&mut self, item: ItemId, max: u64) -> u64 {
        match self {
            Self::Bulk(b) if b.kind() == Some(item) => {
                let n = max.min(u64::from(u32::MAX)) as u32;
                b.extract(n).map_or(0, |s| u64::from(s.count))
            }
            Self::Bulk(_) => 0,
            Self::Compress(c) => c.extract(item, max),
        }
    }
}
