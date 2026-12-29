//! `MWD2` 条目与帧体线协议编解码辅助（含 `DropAsk` 与 varint 工具）。

use super::wire::{
    DropFeedEntry, DropFeedEvent, DropFrame, DropSpaceRef, DROP_FLAG_HAS_IMPACT,
    DROP_FLAG_HAS_SPACE, DROP_FLAG_KNOWN, DROP_FLAG_RESERVED, MAX_DROPS, MAX_DROP_EVENTS,
    MAX_DROP_FRAME, MAX_DROP_REMOVED,
};
use super::wire_prims::{
    put_coord3, put_i32_zz, put_opt_u32, put_str, put_u64, take_coord3, take_count, take_i32_zz,
    take_opt_u32, take_slice, take_str, take_u32, take_u64, take_u8,
};
use anyhow::{ensure, Result};

const HEAD_FULL: u8 = 1 << 0;
const HEAD_ACTIVE_MOVING: u8 = 1 << 1;
const HEAD_UNCHANGED: u8 = 1 << 2;
const HEAD_KNOWN: u8 = HEAD_FULL | HEAD_ACTIVE_MOVING | HEAD_UNCHANGED;

pub(super) fn encode_frame(f: &DropFrame) -> Result<Vec<u8>> {
    ensure!(f.upserts.len() <= MAX_DROPS, "too many drop upserts");
    ensure!(
        f.removed.len() <= MAX_DROP_REMOVED,
        "too many removed drops"
    );
    ensure!(f.events.len() <= MAX_DROP_EVENTS, "too many drop events");
    ensure!(!f.dim.is_empty(), "empty drop frame dimension");
    let mut out = Vec::with_capacity(if f.unchanged { 24 } else { 128 });
    let head = u8::from(f.full) | (u8::from(f.active_moving) << 1) | (u8::from(f.unchanged) << 2);
    out.push(head);
    put_u64(&mut out, f.viewer_id);
    put_str(&mut out, &f.dim)?;
    put_u64(&mut out, f.now_ms);
    put_u64(&mut out, f.rev);
    put_u64(&mut out, f.event_seq);
    if f.unchanged {
        ensure!(
            f.items.is_empty()
                && f.upserts.is_empty()
                && f.removed.is_empty()
                && f.events.is_empty(),
            "unchanged drop frame must have empty body"
        );
        ensure!(out.len() <= MAX_DROP_FRAME, "drop frame too large");
        return Ok(out);
    }
    let item_len = f.items.len();
    put_u64(&mut out, item_len as u64);
    for name in &f.items {
        put_str(&mut out, name)?;
    }
    put_u64(&mut out, f.upserts.len() as u64);
    for entry in &f.upserts {
        encode_entry(&mut out, entry, item_len)?;
    }
    put_u64(&mut out, f.removed.len() as u64);
    for &id in &f.removed {
        put_u64(&mut out, id);
    }
    put_u64(&mut out, f.events.len() as u64);
    for event in &f.events {
        encode_event(&mut out, event, item_len)?;
    }
    ensure!(out.len() <= MAX_DROP_FRAME, "drop frame too large");
    Ok(out)
}

pub(super) fn decode_frame(bytes: &[u8]) -> Result<DropFrame> {
    ensure!(bytes.len() <= MAX_DROP_FRAME, "drop frame too large");
    let mut cur = bytes;
    let head = take_u8(&mut cur)?;
    ensure!(head & !HEAD_KNOWN == 0, "invalid drop frame header flags");
    let (full, active_moving, unchanged) = (
        head & HEAD_FULL != 0,
        head & HEAD_ACTIVE_MOVING != 0,
        head & HEAD_UNCHANGED != 0,
    );
    let viewer_id = take_u64(&mut cur)?;
    let dim = take_str(&mut cur)?;
    let (now_ms, rev, event_seq) = (
        take_u64(&mut cur)?,
        take_u64(&mut cur)?,
        take_u64(&mut cur)?,
    );
    if unchanged {
        ensure!(cur.is_empty(), "trailing bytes in unchanged drop frame");
        return Ok(DropFrame {
            viewer_id,
            dim,
            now_ms,
            rev,
            event_seq,
            full,
            active_moving,
            unchanged: true,
            ..DropFrame::default()
        });
    }
    let item_len = take_count(&mut cur, MAX_DROPS + MAX_DROP_EVENTS, "items")?;
    let mut items = Vec::with_capacity(item_len.min(64));
    for _ in 0..item_len {
        items.push(take_str(&mut cur)?);
    }
    let upsert_len = take_count(&mut cur, MAX_DROPS, "upserts")?;
    let mut upserts = Vec::with_capacity(upsert_len.min(64));
    for _ in 0..upsert_len {
        upserts.push(decode_entry(&mut cur, item_len)?);
    }
    let removed_len = take_count(&mut cur, MAX_DROP_REMOVED, "removed")?;
    let mut removed = Vec::with_capacity(removed_len.min(64));
    for _ in 0..removed_len {
        removed.push(take_u64(&mut cur)?);
    }
    let event_len = take_count(&mut cur, MAX_DROP_EVENTS, "events")?;
    let mut events = Vec::with_capacity(event_len.min(64));
    for _ in 0..event_len {
        events.push(decode_event(&mut cur, item_len)?);
    }
    ensure!(cur.is_empty(), "trailing bytes in drop frame");
    Ok(DropFrame {
        viewer_id,
        dim,
        now_ms,
        rev,
        event_seq,
        full,
        active_moving,
        unchanged: false,
        items,
        upserts,
        removed,
        events,
    })
}

fn encode_entry(out: &mut Vec<u8>, e: &DropFeedEntry, item_len: usize) -> Result<()> {
    ensure!(
        (e.item_slot as usize) < item_len,
        "drop item_slot out of bounds"
    );
    ensure!(
        e.flags & DROP_FLAG_RESERVED == 0,
        "reserved drop flag bit set"
    );
    ensure!(e.flags & !DROP_FLAG_KNOWN == 0, "unknown drop flag bit set");
    ensure!(
        (e.flags & DROP_FLAG_HAS_IMPACT != 0) == e.impact_mm_s.is_some(),
        "HAS_IMPACT flag mismatch"
    );
    ensure!(
        (e.flags & DROP_FLAG_HAS_SPACE != 0) == e.space.is_some(),
        "HAS_SPACE flag mismatch"
    );
    put_u64(out, e.id);
    put_u64(out, u64::from(e.item_slot));
    put_u64(out, u64::from(e.count));
    put_coord3(out, e.pos_mm);
    e.vel_mm_s.into_iter().for_each(|v| put_i32_zz(out, v));
    put_u64(out, u64::from(e.age_ms));
    out.push(e.flags);
    if let Some(impact) = e.impact_mm_s {
        out.extend_from_slice(&impact.to_le_bytes());
    }
    if let Some(space) = &e.space {
        put_u64(out, u64::from(space.space_id));
        put_str(out, &space.frame)?;
        put_coord3(out, space.local_pos_mm);
    }
    Ok(())
}

fn decode_entry(cur: &mut &[u8], item_len: usize) -> Result<DropFeedEntry> {
    let (id, item_slot) = (take_u64(cur)?, take_u32(cur)?);
    ensure!(
        (item_slot as usize) < item_len,
        "drop item_slot out of bounds"
    );
    let count = take_u32(cur)?;
    let pos_mm = take_coord3(cur)?;
    let vel_mm_s = [take_i32_zz(cur)?, take_i32_zz(cur)?, take_i32_zz(cur)?];
    let age_ms = take_u32(cur)?;
    let flags = take_u8(cur)?;
    ensure!(
        flags & DROP_FLAG_RESERVED == 0,
        "reserved drop flag bit set"
    );
    let impact_mm_s = if flags & DROP_FLAG_HAS_IMPACT != 0 {
        Some(u16::from_le_bytes(take_slice(cur, 2)?.try_into()?))
    } else {
        None
    };
    let space = if flags & DROP_FLAG_HAS_SPACE != 0 {
        Some(DropSpaceRef {
            space_id: take_u32(cur)?,
            frame: take_str(cur)?,
            local_pos_mm: take_coord3(cur)?,
        })
    } else {
        None
    };
    Ok(DropFeedEntry {
        id,
        item_slot,
        count,
        pos_mm,
        vel_mm_s,
        age_ms,
        flags,
        impact_mm_s,
        space,
    })
}

fn encode_event(out: &mut Vec<u8>, event: &DropFeedEvent, item_len: usize) -> Result<()> {
    match event {
        DropFeedEvent::Collected {
            seq,
            drop_id,
            collector_id,
            from_pos_mm,
            space_id,
            item_slot,
            count,
        } => {
            ensure!(
                (*item_slot as usize) < item_len,
                "event item_slot out of bounds"
            );
            out.push(0);
            put_u64(out, *seq);
            put_u64(out, *drop_id);
            put_u64(out, *collector_id);
            put_coord3(out, *from_pos_mm);
            put_opt_u32(out, *space_id);
            put_u64(out, u64::from(*item_slot));
            put_u64(out, u64::from(*count));
        }
        DropFeedEvent::Merged {
            seq,
            survivor_id,
            absorbed_id,
            pos_mm,
            space_id,
        } => {
            out.push(1);
            put_u64(out, *seq);
            put_u64(out, *survivor_id);
            put_u64(out, *absorbed_id);
            put_coord3(out, *pos_mm);
            put_opt_u32(out, *space_id);
        }
    }
    Ok(())
}

fn decode_event(cur: &mut &[u8], item_len: usize) -> Result<DropFeedEvent> {
    match take_u8(cur)? {
        0 => {
            let (seq, drop_id, collector_id) = (take_u64(cur)?, take_u64(cur)?, take_u64(cur)?);
            let (from_pos_mm, space_id, item_slot) =
                (take_coord3(cur)?, take_opt_u32(cur)?, take_u32(cur)?);
            ensure!(
                (item_slot as usize) < item_len,
                "event item_slot out of bounds"
            );
            let count = take_u32(cur)?;
            Ok(DropFeedEvent::Collected {
                seq,
                drop_id,
                collector_id,
                from_pos_mm,
                space_id,
                item_slot,
                count,
            })
        }
        1 => Ok(DropFeedEvent::Merged {
            seq: take_u64(cur)?,
            survivor_id: take_u64(cur)?,
            absorbed_id: take_u64(cur)?,
            pos_mm: take_coord3(cur)?,
            space_id: take_opt_u32(cur)?,
        }),
        _ => anyhow::bail!("invalid drop event tag"),
    }
}
