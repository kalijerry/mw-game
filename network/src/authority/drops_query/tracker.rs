//! 维度级掉落物增量追踪器与全向近邻裁剪。
//!
//! 挂载在 `DimensionState` 内，随 `AuthorityState::in_dim` 换入换出实现多维度严格隔离。
//! 全部时间窗口严格使用游戏时间 `now_ms`，不读墙钟，不持有任何锁。

use super::tracker_events::{collect_viewer_events, empty_frame};
use super::tracker_sync::{build_entries, ingest_events};
use super::wire::{
    DropAsk, DropFeedEntry, DropFrame, DropSpaceRef, DROP_EVENT_WINDOW_MS, MAX_DROPS,
    MAX_DROP_REMOVED,
};
use crate::authority::decks::Decks;
use crate::authority::grants::AuthorityGrants;
use crate::coords::{chunk_of_mm, to_mm};
use anyhow::Result;
use mw_coord::{dist_sq, Coord};
use mw_mod_drops::{DropsSnapshot, FLAG_SLEEPING};
use mw_session::PlayerId;
use mw_world::{ChunkPos, NameTable};
use std::collections::{BTreeMap, VecDeque};

/// 水平与竖直近邻筛选的最大区块半径（完整覆盖头顶 `[0,+1,0]` 与全部对角区块）。
pub(super) const MAX_NEAR_H: u8 = 4;
pub(super) const MAX_NEAR_V: u8 = 3;

#[derive(Clone, Debug)]
pub(super) struct TrackedDrop {
    pub(super) id: u64,
    pub(super) item_key: String,
    pub(super) count: u32,
    pub(super) pos_mm: [Coord; 3],
    pub(super) vel_mm_s: [i32; 3],
    pub(super) age_ms: u32,
    pub(super) flags: u8,
    pub(super) impact_mm_s: Option<u16>,
    pub(super) space: Option<DropSpaceRef>,
    pub(super) last_changed_rev: u64,
}

impl TrackedDrop {
    fn same_state(&self, other: &Self) -> bool {
        self.item_key == other.item_key
            && self.count == other.count
            && self.pos_mm == other.pos_mm
            && self.vel_mm_s == other.vel_mm_s
            && self.flags == other.flags
            && self.impact_mm_s == other.impact_mm_s
            && self.space == other.space
    }
}

#[derive(Clone, Debug)]
struct Tombstone {
    rev: u64,
    id: u64,
    last_chunk: ChunkPos,
}

#[derive(Clone, Debug)]
pub(super) enum RawEvent {
    Collected {
        drop_id: u64,
        collector_id: u64,
        from_pos_mm: [Coord; 3],
        space_id: Option<u32>,
        item_key: String,
        count: u32,
    },
    Merged {
        survivor_id: u64,
        absorbed_id: u64,
        pos_mm: [Coord; 3],
        space_id: Option<u32>,
    },
}

#[derive(Clone, Debug)]
pub(super) struct TimedEvent {
    pub(super) at_ms: u64,
    pub(super) seq: u64,
    pub(super) event: RawEvent,
}

/// 单个维度的无状态增量掉落物追踪器（仅内存态，不落盘）。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct DropFeedTracker {
    synced: bool,
    dim: String,
    pub(super) now_ms: u64,
    pub(super) rev: u64,
    news_rev: u64,
    pub(super) event_seq: u64,
    pub(super) last_snap_event_seq: u64,
    pub(super) active_moving: bool,
    tombstone_floor_rev: u64,
    pub(super) entries: BTreeMap<u64, TrackedDrop>,
    removed: VecDeque<Tombstone>,
    pub(super) events: VecDeque<TimedEvent>,
}

impl DropFeedTracker {
    /// 是否已完成至少一次快照同步（用于冷启动补齐已存盘休眠掉落物）。
    pub(in crate::authority) fn is_synced(&self) -> bool {
        self.synced
    }

    /// 供 `MWW1` 读取的掉落物生命周期唤醒修订号（不在移动每拍递增）。
    pub(in crate::authority) fn news_rev(&self) -> u64 {
        self.news_rev
    }

    /// 从最新权威快照同步追踪表与事件环；仅在真实变动时递增 `rev`。
    pub(in crate::authority) fn sync(
        &mut self,
        snap: &DropsSnapshot,
        items: &NameTable,
        explicit_items: bool,
        dim: &str,
        decks: &Decks,
        now_ms: u64,
    ) -> Result<()> {
        let next_entries = build_entries(snap, items, explicit_items, dim, decks, now_ms)?;
        self.synced = true;
        self.dim = dim.to_owned();
        self.now_ms = now_ms;
        self.prune_events(now_ms);
        let prev_active = self.active_moving;
        let next_active = next_entries.values().any(|e| e.flags & FLAG_SLEEPING == 0);
        let events_added = ingest_events(self, snap, items, explicit_items, dim, decks, now_ms)?;

        let mut spawned = false;
        let mut removed_any = false;
        let mut state_changed = false;
        let next_rev = self.rev.saturating_add(1);

        let vanished: Vec<(u64, ChunkPos)> = self
            .entries
            .iter()
            .filter(|(id, _)| !next_entries.contains_key(id))
            .map(|(&id, e)| (id, chunk_of_mm(e.pos_mm)))
            .collect();
        if !vanished.is_empty() {
            removed_any = true;
            state_changed = true;
            for (id, last_chunk) in vanished {
                self.entries.remove(&id);
                self.push_tombstone(next_rev, id, last_chunk);
            }
        }
        for (id, mut entry) in next_entries {
            match self.entries.get_mut(&id) {
                Some(old) => {
                    // 年龄仅就地更新供下次发送，不触发增量修订，避免静止堆每拍重复下发。
                    old.age_ms = entry.age_ms;
                    if !old.same_state(&entry) {
                        entry.last_changed_rev = next_rev;
                        *old = entry;
                        state_changed = true;
                    }
                }
                None => {
                    spawned = true;
                    state_changed = true;
                    entry.last_changed_rev = next_rev;
                    self.entries.insert(id, entry);
                }
            }
        }
        if state_changed || events_added {
            self.rev = next_rev;
        }
        self.active_moving = next_active;
        if (!prev_active && next_active) || spawned || removed_any || events_added {
            self.news_rev = self.news_rev.saturating_add(1);
        }
        Ok(())
    }

    /// 为已鉴权观看者构造按全向近邻裁剪、去重物品表与 512 上限截断的 `DropFrame`。
    pub(super) fn build_frame(
        &self,
        viewer: PlayerId,
        ticket: &[u8; 32],
        feet: Option<[f64; 3]>,
        grants: &AuthorityGrants,
        dim: &str,
        ask: DropAsk,
    ) -> DropFrame {
        let full = ask.want_full
            || ask.last_rev > self.rev
            || ask.last_event_seq > self.event_seq
            || (ask.last_rev != 0 && ask.last_rev < self.tombstone_floor_rev);
        let Some(feet) = feet else {
            return empty_frame(viewer, dim, self, full, !full);
        };
        let center = super::super::presence::chunk_of(feet);
        let feet_mm = to_mm(feet).unwrap_or([0; 3]);
        let [view_h, view_v] = grants.view_of(viewer);
        let near = |c: ChunkPos| {
            c.x.abs_diff(center.x) <= u64::from(view_h.min(MAX_NEAR_H))
                && c.z.abs_diff(center.z) <= u64::from(view_h.min(MAX_NEAR_H))
                && c.y.abs_diff(center.y) <= u64::from(view_v.min(MAX_NEAR_V))
                && grants.authorize(ticket, c).is_some()
        };

        let mut visible: Vec<&TrackedDrop> = self
            .entries
            .values()
            .filter(|e| near(chunk_of_mm(e.pos_mm)))
            .collect();
        if visible.len() > MAX_DROPS {
            visible.sort_by_key(|e| (dist_sq(e.pos_mm, feet_mm), e.id));
            visible.truncate(MAX_DROPS);
        }

        let mut item_slots: BTreeMap<String, u32> = BTreeMap::new();
        let mut items: Vec<String> = Vec::new();
        let mut intern = |key: &str| -> u32 {
            if let Some(&slot) = item_slots.get(key) {
                return slot;
            }
            let slot = items.len() as u32;
            items.push(key.to_owned());
            item_slots.insert(key.to_owned(), slot);
            slot
        };
        let upserts: Vec<DropFeedEntry> = visible
            .into_iter()
            .filter(|e| full || e.last_changed_rev > ask.last_rev)
            .map(|e| DropFeedEntry {
                id: e.id,
                item_slot: intern(&e.item_key),
                count: e.count,
                pos_mm: e.pos_mm,
                vel_mm_s: e.vel_mm_s,
                age_ms: e.age_ms,
                flags: e.flags,
                impact_mm_s: e.impact_mm_s,
                space: e.space.clone(),
            })
            .collect();
        let removed: Vec<u64> = if full {
            Vec::new()
        } else {
            self.removed
                .iter()
                .filter(|t| {
                    t.rev > ask.last_rev && grants.authorize(ticket, t.last_chunk).is_some()
                })
                .map(|t| t.id)
                .collect()
        };
        let events = collect_viewer_events(self, ask.last_event_seq, &near, &mut intern);
        if !full && upserts.is_empty() && removed.is_empty() && events.is_empty() {
            return empty_frame(viewer, dim, self, false, true);
        }
        DropFrame {
            viewer_id: viewer.0,
            dim: dim.to_owned(),
            now_ms: self.now_ms,
            rev: self.rev,
            event_seq: self.event_seq,
            full,
            active_moving: self.active_moving,
            unchanged: false,
            items,
            upserts,
            removed,
            events,
        }
    }

    fn prune_events(&mut self, now_ms: u64) {
        while let Some(front) = self.events.front() {
            if now_ms.saturating_sub(front.at_ms) > DROP_EVENT_WINDOW_MS {
                self.events.pop_front();
            } else {
                break;
            }
        }
    }

    fn push_tombstone(&mut self, rev: u64, id: u64, last_chunk: ChunkPos) {
        self.removed.push_back(Tombstone {
            rev,
            id,
            last_chunk,
        });
        while self.removed.len() > MAX_DROP_REMOVED {
            if let Some(evicted) = self.removed.pop_front() {
                self.tombstone_floor_rev =
                    self.tombstone_floor_rev.max(evicted.rev.saturating_add(1));
            }
        }
    }
}
