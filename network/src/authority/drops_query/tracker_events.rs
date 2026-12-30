//! `DropFeedTracker` 事件表收集与空闲帧构造辅助。

use super::tracker::{DropFeedTracker, RawEvent};
use super::wire::{DropFeedEvent, DropFrame, DROP_EVENT_WINDOW_MS};
use crate::coords::chunk_of_mm;
use mw_session::PlayerId;
use mw_world::ChunkPos;

pub(super) fn collect_viewer_events(
    tracker: &DropFeedTracker,
    last_event_seq: u64,
    near: &impl Fn(ChunkPos) -> bool,
    intern: &mut impl FnMut(&str) -> u32,
) -> Vec<DropFeedEvent> {
    let since_seq = if last_event_seq > tracker.event_seq {
        0
    } else {
        last_event_seq
    };
    let mut out = Vec::new();
    for ev in &tracker.events {
        if ev.seq <= since_seq || tracker.now_ms.saturating_sub(ev.at_ms) > DROP_EVENT_WINDOW_MS {
            continue;
        }
        match &ev.event {
            RawEvent::Collected {
                drop_id,
                collector_id,
                from_pos_mm,
                space_id,
                item_key,
                count,
            } if near(chunk_of_mm(*from_pos_mm)) => out.push(DropFeedEvent::Collected {
                seq: ev.seq,
                drop_id: *drop_id,
                collector_id: *collector_id,
                from_pos_mm: *from_pos_mm,
                space_id: *space_id,
                item_slot: intern(item_key),
                count: *count,
            }),
            RawEvent::Merged {
                survivor_id,
                absorbed_id,
                pos_mm,
                space_id,
            } if near(chunk_of_mm(*pos_mm)) => out.push(DropFeedEvent::Merged {
                seq: ev.seq,
                survivor_id: *survivor_id,
                absorbed_id: *absorbed_id,
                pos_mm: *pos_mm,
                space_id: *space_id,
            }),
            _ => {}
        }
    }
    out
}

pub(super) fn empty_frame(
    viewer: PlayerId,
    dim: &str,
    tracker: &DropFeedTracker,
    full: bool,
    unchanged: bool,
) -> DropFrame {
    DropFrame {
        viewer_id: viewer.0,
        dim: dim.to_owned(),
        now_ms: tracker.now_ms,
        rev: tracker.rev,
        event_seq: tracker.event_seq,
        full,
        active_moving: tracker.active_moving,
        unchanged,
        ..DropFrame::default()
    }
}
