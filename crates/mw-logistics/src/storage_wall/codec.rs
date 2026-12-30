//! Compact deterministic binary codec for bulk storage wall snapshots and
//! compression ladders.
//!
//! All coordinates use [`mw_coord::put3`] / [`mw_coord::take3`] (64-bit
//! `Coord`). Decoding builds a fresh value, validates every invariant, and
//! never panics on malformed or truncated input.

use super::compress::CompressLadder;
use super::snapshot::{
    BulkSlotRecord, CompressSlotRecord, WallCodecError, WallSlotRecord, WallSnapshot,
    MAX_LABEL_BYTES, MAX_LADDER_TIERS, MAX_WALL_SLOTS,
};

/// Format version byte written first in every encoded blob.
pub const WALL_CODEC_VERSION: u8 = 1;

const TAG_BULK: u8 = 1;
const TAG_COMPRESS: u8 = 2;

const FLAG_LOCK_OPEN: u8 = 1 << 0;
const FLAG_HAS_KIND: u8 = 1 << 1;
const FLAG_HAS_VOID: u8 = 1 << 2;
const FLAG_HAS_LABEL: u8 = 1 << 3;
const BULK_FLAG_MASK: u8 = FLAG_LOCK_OPEN | FLAG_HAS_KIND | FLAG_HAS_VOID | FLAG_HAS_LABEL;

const FLAG_LOCKED: u8 = 1 << 0;
const FLAG_VOID_OVERFLOW: u8 = 1 << 1;
const COMPRESS_FLAG_MASK: u8 = FLAG_LOCKED | FLAG_VOID_OVERFLOW;

/// Encodes a [`CompressLadder`] as compact little-endian bytes.
pub fn encode_compress_ladder(ladder: &CompressLadder) -> Result<Vec<u8>, WallCodecError> {
    let tiers = ladder.tiers();
    if tiers.len() > MAX_LADDER_TIERS {
        return Err(WallCodecError::TooManyTiers(tiers.len()));
    }
    let mut out = Vec::with_capacity(2 + tiers.len() * 12);
    out.push(WALL_CODEC_VERSION);
    write_ladder_body(&mut out, ladder)?;
    Ok(out)
}

/// Decodes and validates a [`CompressLadder`] written by [`encode_compress_ladder`].
pub fn decode_compress_ladder(bytes: &[u8]) -> Result<CompressLadder, WallCodecError> {
    let mut r = Reader::new(bytes)?;
    let ladder = read_ladder_body(&mut r)?;
    r.finish()?;
    Ok(ladder)
}

/// Validates and encodes a [`WallSnapshot`] as deterministic binary bytes.
pub fn encode_wall_snapshot(snapshot: &WallSnapshot) -> Result<Vec<u8>, WallCodecError> {
    snapshot.validate()?;
    let mut out = Vec::with_capacity(32 + snapshot.slots.len() * 48);
    out.push(WALL_CODEC_VERSION);
    mw_coord::put3(&mut out, snapshot.origin);
    out.extend_from_slice(&snapshot.range.to_le_bytes());
    out.extend_from_slice(&(snapshot.slots.len() as u32).to_le_bytes());
    for (cell, slot) in &snapshot.slots {
        mw_coord::put3(&mut out, *cell);
        match slot {
            WallSlotRecord::Bulk(b) => {
                out.push(TAG_BULK);
                write_bulk_slot(&mut out, b)?;
            }
            WallSlotRecord::Compress(c) => {
                out.push(TAG_COMPRESS);
                write_compress_slot(&mut out, c)?;
            }
        }
    }
    Ok(out)
}

/// Decodes and strictly validates a [`WallSnapshot`] written by [`encode_wall_snapshot`].
pub fn decode_wall_snapshot(bytes: &[u8]) -> Result<WallSnapshot, WallCodecError> {
    let mut r = Reader::new(bytes)?;
    let origin = r.cell()?;
    let range = r.i32()?;
    if range < 0 {
        return Err(WallCodecError::InvalidRange(range));
    }
    let count = r.u32()? as usize;
    if count > MAX_WALL_SLOTS {
        return Err(WallCodecError::TooManySlots(count));
    }
    let mut slots = Vec::with_capacity(count);
    for _ in 0..count {
        let cell = r.cell()?;
        let tag = r.u8()?;
        let slot = match tag {
            TAG_BULK => WallSlotRecord::Bulk(read_bulk_slot(&mut r)?),
            TAG_COMPRESS => WallSlotRecord::Compress(read_compress_slot(&mut r)?),
            other => return Err(WallCodecError::InvalidUnitTag(other)),
        };
        slots.push((cell, slot));
    }
    r.finish()?;
    let snapshot = WallSnapshot {
        origin,
        range,
        slots,
    };
    snapshot.validate()?;
    Ok(snapshot)
}

fn write_ladder_body(out: &mut Vec<u8>, ladder: &CompressLadder) -> Result<(), WallCodecError> {
    let tiers = ladder.tiers();
    if tiers.len() > MAX_LADDER_TIERS {
        return Err(WallCodecError::TooManyTiers(tiers.len()));
    }
    out.push(tiers.len() as u8);
    for tier in tiers {
        out.extend_from_slice(&tier.item.to_le_bytes());
        out.extend_from_slice(&tier.units.to_le_bytes());
    }
    Ok(())
}

fn read_ladder_body(r: &mut Reader<'_>) -> Result<CompressLadder, WallCodecError> {
    let count = usize::from(r.u8()?);
    if count > MAX_LADDER_TIERS {
        return Err(WallCodecError::TooManyTiers(count));
    }
    let mut raw = Vec::with_capacity(count);
    for _ in 0..count {
        let item = r.u32()?;
        let units = r.u64()?;
        raw.push((item, units));
    }
    CompressLadder::new(raw).ok_or(WallCodecError::InvalidLadder)
}

fn write_bulk_slot(out: &mut Vec<u8>, b: &BulkSlotRecord) -> Result<(), WallCodecError> {
    b.validate()?;
    let mut flags = 0u8;
    if b.lock_open {
        flags |= FLAG_LOCK_OPEN;
    }
    if b.kind.is_some() {
        flags |= FLAG_HAS_KIND;
    }
    if b.void_confirmed.is_some() {
        flags |= FLAG_HAS_VOID;
    }
    if b.label.is_some() {
        flags |= FLAG_HAS_LABEL;
    }
    out.push(flags);
    out.push(b.expanders);
    if let Some(kind) = b.kind {
        out.extend_from_slice(&kind.to_le_bytes());
    }
    out.extend_from_slice(&b.count.to_le_bytes());
    if let Some(void_kind) = b.void_confirmed {
        out.extend_from_slice(&void_kind.to_le_bytes());
    }
    if let Some(label) = &b.label {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.extend_from_slice(&b.destroyed.to_le_bytes());
    Ok(())
}

fn read_bulk_slot(r: &mut Reader<'_>) -> Result<BulkSlotRecord, WallCodecError> {
    let flags = r.u8()?;
    if flags & !BULK_FLAG_MASK != 0 {
        return Err(WallCodecError::InvalidFlags(flags));
    }
    let expanders = r.u8()?;
    let kind = if flags & FLAG_HAS_KIND != 0 {
        Some(r.u32()?)
    } else {
        None
    };
    let count = r.u32()?;
    let void_confirmed = if flags & FLAG_HAS_VOID != 0 {
        Some(r.u32()?)
    } else {
        None
    };
    let label = if flags & FLAG_HAS_LABEL != 0 {
        let len = usize::from(r.u8()?);
        if len > MAX_LABEL_BYTES {
            return Err(WallCodecError::LabelTooLong(len));
        }
        let s = std::str::from_utf8(r.take(len)?).map_err(|_| WallCodecError::InvalidUtf8)?;
        Some(s.to_string())
    } else {
        None
    };
    let destroyed = r.u64()?;
    let slot = BulkSlotRecord {
        kind,
        count,
        expanders,
        lock_open: flags & FLAG_LOCK_OPEN != 0,
        void_confirmed,
        label,
        destroyed,
    };
    slot.validate()?;
    Ok(slot)
}

fn write_compress_slot(out: &mut Vec<u8>, c: &CompressSlotRecord) -> Result<(), WallCodecError> {
    c.validate()?;
    let mut flags = 0u8;
    if c.locked {
        flags |= FLAG_LOCKED;
    }
    if c.void_overflow {
        flags |= FLAG_VOID_OVERFLOW;
    }
    out.push(flags);
    write_ladder_body(out, &c.ladder)?;
    out.extend_from_slice(&c.total.to_le_bytes());
    out.extend_from_slice(&c.capacity.to_le_bytes());
    out.extend_from_slice(&c.destroyed.to_le_bytes());
    Ok(())
}

fn read_compress_slot(r: &mut Reader<'_>) -> Result<CompressSlotRecord, WallCodecError> {
    let flags = r.u8()?;
    if flags & !COMPRESS_FLAG_MASK != 0 {
        return Err(WallCodecError::InvalidFlags(flags));
    }
    let ladder = read_ladder_body(r)?;
    let total = r.u64()?;
    let capacity = r.u64()?;
    let destroyed = r.u64()?;
    let slot = CompressSlotRecord {
        ladder,
        total,
        capacity,
        locked: flags & FLAG_LOCKED != 0,
        void_overflow: flags & FLAG_VOID_OVERFLOW != 0,
        destroyed,
    };
    slot.validate()?;
    Ok(slot)
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, WallCodecError> {
        match bytes.split_first() {
            Some((&WALL_CODEC_VERSION, rest)) => Ok(Self { rest }),
            Some((&v, _)) => Err(WallCodecError::UnsupportedVersion(v)),
            None => Err(WallCodecError::Empty),
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WallCodecError> {
        if self.rest.len() < n {
            return Err(WallCodecError::Truncated);
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, WallCodecError> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, WallCodecError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, WallCodecError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, WallCodecError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn cell(&mut self) -> Result<crate::Cell, WallCodecError> {
        mw_coord::take3(&mut self.rest).map_err(|_| WallCodecError::InvalidCoord)
    }

    fn finish(&self) -> Result<(), WallCodecError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(WallCodecError::TrailingBytes(self.rest.len()))
        }
    }
}
