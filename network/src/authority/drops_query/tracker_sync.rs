//! `DropFeedTracker` 快照构建与瞬态收集/合并事件摄入辅助。

use super::tracker::{DropFeedTracker, RawEvent, TimedEvent, TrackedDrop};
use super::wire::{DropSpaceRef, DROP_FLAG_HAS_IMPACT, DROP_FLAG_HAS_SPACE, MAX_DROP_EVENTS};
use crate::authority::decks::Decks;
use crate::authority::drop_space::{local_pos_mm, outer_pos_mm};
use crate::coords::to_mm;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_mod_drops::{DropCollected, DropMerged, DropsSnapshot};
use mw_world::NameTable;
use std::collections::BTreeMap;

/// 模拟层低 5 位运动标志掩码。
const SIM_FLAG_MASK: u8 = 0x1F;

pub(super) fn build_entries(
    snap: &DropsSnapshot,
    items: &NameTable,
    explicit_items: bool,
    dim: &str,
    decks: &Decks,
    now_ms: u64,
) -> Result<BTreeMap<u64, TrackedDrop>> {
    let mut out = BTreeMap::new();
    for d in &snap.drops {
        let loc = snap.location_of(d.id);
        if loc.space.is_some() && loc.dim != dim {
            continue;
        }
        let Some(pos_mm) = outer_pos_mm(decks, dim, &loc, d.pos, now_ms) else {
            continue;
        };
        let space = match loc.space {
            Some(space_id) => {
                let local_mm = local_pos_mm(d.pos).context("drop local pos outside range")?;
                Some(DropSpaceRef {
                    space_id,
                    frame: loc.frame,
                    local_pos_mm: local_mm,
                })
            }
            None => None,
        };
        let impact_mm_s = to_impact_mm_s(d.impact_speed);
        let mut flags = d.flags & SIM_FLAG_MASK;
        if space.is_some() {
            flags |= DROP_FLAG_HAS_SPACE;
        }
        if impact_mm_s.is_some() {
            flags |= DROP_FLAG_HAS_IMPACT;
        }
        let item_key = resolve_item_key(items, explicit_items, d.item)?;
        ensure!(
            out.insert(
                d.id,
                TrackedDrop {
                    id: d.id,
                    item_key,
                    count: d.count,
                    pos_mm,
                    vel_mm_s: to_mm_s(d.vel),
                    age_ms: to_age_ms(d.age),
                    flags,
                    impact_mm_s,
                    space,
                    last_changed_rev: 0,
                },
            )
            .is_none(),
            "duplicate drop"
        );
    }
    Ok(out)
}

pub(super) fn ingest_events(
    tracker: &mut DropFeedTracker,
    snap: &DropsSnapshot,
    items: &NameTable,
    explicit_items: bool,
    dim: &str,
    decks: &Decks,
    now_ms: u64,
) -> Result<bool> {
    if snap.event_seq < tracker.last_snap_event_seq {
        tracker.last_snap_event_seq = 0;
    }
    enum Pending {
        C(DropCollected),
        M(DropMerged),
    }
    let mut ordered: Vec<(u64, Pending)> = snap
        .recent_collected
        .iter()
        .copied()
        .filter(|(seq, _)| *seq > tracker.last_snap_event_seq)
        .map(|(s, e)| (s, Pending::C(e)))
        .chain(
            snap.recent_merged
                .iter()
                .copied()
                .filter(|(seq, _)| *seq > tracker.last_snap_event_seq)
                .map(|(s, e)| (s, Pending::M(e))),
        )
        .collect();
    ordered.sort_by_key(|(s, _)| *s);

    let mut added = false;
    for (snap_seq, pending) in ordered {
        tracker.last_snap_event_seq = tracker.last_snap_event_seq.max(snap_seq);
        let event = match pending {
            Pending::C(e) => {
                let prev = tracker.entries.get(&e.drop_id);
                let space_id = prev.and_then(|p| p.space.as_ref().map(|s| s.space_id));
                let from_pos_mm = resolve_event_pos(decks, space_id, e.from_pos, now_ms)
                    .or_else(|| prev.map(|p| p.pos_mm));
                let Some(from_pos_mm) = from_pos_mm else {
                    continue;
                };
                let item_key = resolve_item_key(items, explicit_items, e.item)?;
                RawEvent::Collected {
                    drop_id: e.drop_id,
                    collector_id: e.collector_id,
                    from_pos_mm,
                    space_id,
                    item_key,
                    count: e.count,
                }
            }
            Pending::M(e) => {
                let space_id = match snap.locs.get(&e.survivor_id) {
                    Some(loc) if loc.space.is_some() && loc.dim != dim => continue,
                    Some(loc) => loc.space,
                    None => tracker
                        .entries
                        .get(&e.survivor_id)
                        .and_then(|p| p.space.as_ref().map(|s| s.space_id)),
                };
                let Some(pos_mm) = resolve_event_pos(decks, space_id, e.pos, now_ms) else {
                    continue;
                };
                RawEvent::Merged {
                    survivor_id: e.survivor_id,
                    absorbed_id: e.absorbed_id,
                    pos_mm,
                    space_id,
                }
            }
        };
        tracker.event_seq = tracker.event_seq.saturating_add(1);
        tracker.events.push_back(TimedEvent {
            at_ms: now_ms,
            seq: tracker.event_seq,
            event,
        });
        while tracker.events.len() > MAX_DROP_EVENTS {
            tracker.events.pop_front();
        }
        added = true;
    }
    tracker.last_snap_event_seq = tracker.last_snap_event_seq.max(snap.event_seq);
    Ok(added)
}

fn resolve_item_key(items: &NameTable, explicit: bool, item: u32) -> Result<String> {
    if explicit {
        ensure!(
            (item as usize) < items.names().len(),
            "drop item {item} missing from item table"
        );
        Ok(items.names()[item as usize].clone())
    } else {
        let key = format!("base:legacy_item_{item}");
        ensure!(
            items.names().iter().any(|n| n == &key),
            "missing legacy item {key}"
        );
        Ok(key)
    }
}

fn resolve_event_pos(
    decks: &Decks,
    space_id: Option<u32>,
    pos: [f64; 3],
    now_ms: u64,
) -> Option<[Coord; 3]> {
    let outer = match space_id {
        Some(sid) => decks.at(sid, now_ms)?.placed.point_out(pos),
        None => pos,
    };
    to_mm(outer)
}

fn to_mm_s(vel: [f32; 3]) -> [i32; 3] {
    vel.map(|v| {
        if v.is_finite() {
            (f64::from(v) * 1000.0)
                .round()
                .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
        } else {
            0
        }
    })
}

fn to_age_ms(age: f32) -> u32 {
    if age.is_finite() && age > 0.0 {
        (f64::from(age) * 1000.0)
            .round()
            .clamp(0.0, f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

fn to_impact_mm_s(impact: f32) -> Option<u16> {
    if impact.is_finite() && impact > 0.0 {
        Some(
            (f64::from(impact) * 1000.0)
                .round()
                .clamp(0.0, f64::from(u16::MAX)) as u16,
        )
    } else {
        None
    }
}
