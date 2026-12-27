//! `ChunkTracker` 内部实现：双桶惰性 FIFO 均摊 `O(1)` 淘汰与阶段变化事件队列。

use super::{ChunkStageInfo, StreamChunkStage, StreamDiagEvent, MAX_DIAG_CHUNKS};
use mw_world::ChunkPos;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

const COMPACT_LIMIT: usize = MAX_DIAG_CHUNKS * 2;
const MAX_EVENTS: usize = MAX_DIAG_CHUNKS * 4;

struct Entry {
    stage: StreamChunkStage,
    first_at: Instant,
    entered_at: Instant,
    steps_us: [Option<u64>; StreamChunkStage::COUNT],
    seq: u64,
}

impl Entry {
    fn new(stage: StreamChunkStage, now: Instant, seq: u64) -> Self {
        Self {
            stage,
            first_at: now,
            entered_at: now,
            steps_us: [None; StreamChunkStage::COUNT],
            seq,
        }
    }

    fn move_to(&mut self, stage: StreamChunkStage, now: Instant, seq: u64) -> bool {
        let changed = self.stage != stage;
        if changed {
            let spent = now.saturating_duration_since(self.entered_at).as_micros() as u64;
            let slot = &mut self.steps_us[self.stage.index()];
            *slot = Some(slot.unwrap_or(0).saturating_add(spent));
            self.stage = stage;
            self.entered_at = now;
        }
        self.seq = seq;
        changed
    }
}

fn pop_valid(
    fifo: &mut VecDeque<(u64, ChunkPos)>,
    entries: &HashMap<ChunkPos, Entry>,
    want_shown: bool,
) -> Option<ChunkPos> {
    while let Some((seq, pos)) = fifo.pop_front() {
        if entries
            .get(&pos)
            .is_some_and(|e| e.seq == seq && (e.stage == StreamChunkStage::Shown) == want_shown)
        {
            return Some(pos);
        }
    }
    None
}

fn push_and_compact(
    fifo: &mut VecDeque<(u64, ChunkPos)>,
    entries: &HashMap<ChunkPos, Entry>,
    want_shown: bool,
    seq: u64,
    pos: ChunkPos,
) {
    fifo.push_back((seq, pos));
    if fifo.len() > COMPACT_LIMIT {
        fifo.retain(|(s, p)| {
            entries
                .get(p)
                .is_some_and(|e| e.seq == *s && (e.stage == StreamChunkStage::Shown) == want_shown)
        });
    }
}

#[derive(Default)]
pub(in crate::streamer) struct ChunkTracker {
    enabled: bool,
    seq: u64,
    entries: HashMap<ChunkPos, Entry>,
    shown_fifo: VecDeque<(u64, ChunkPos)>,
    active_fifo: VecDeque<(u64, ChunkPos)>,
    events: Vec<StreamDiagEvent>,
}

impl ChunkTracker {
    pub(in crate::streamer) fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            self.entries.clear();
            self.shown_fifo.clear();
            self.active_fifo.clear();
            self.events.clear();
            self.seq = 0;
        }
    }

    #[inline]
    pub(in crate::streamer) fn enabled(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub(in crate::streamer) fn drain_events(&mut self) -> Vec<StreamDiagEvent> {
        std::mem::take(&mut self.events)
    }

    #[inline]
    fn push_event(&mut self, ev: StreamDiagEvent) {
        if self.events.len() < MAX_EVENTS {
            self.events.push(ev);
        }
    }

    fn evict_if_full(&mut self) {
        while self.entries.len() >= MAX_DIAG_CHUNKS {
            let victim = pop_valid(&mut self.shown_fifo, &self.entries, true)
                .or_else(|| pop_valid(&mut self.active_fifo, &self.entries, false));
            let Some(pos) = victim else {
                break;
            };
            self.entries.remove(&pos);
            self.push_event(StreamDiagEvent::Removed(pos));
        }
    }

    #[inline]
    pub(in crate::streamer) fn mark(&mut self, pos: ChunkPos, stage: StreamChunkStage) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        self.seq = self.seq.wrapping_add(1);
        let seq = self.seq;
        let changed = if let Some(entry) = self.entries.get_mut(&pos) {
            entry.move_to(stage, now, seq)
        } else {
            self.evict_if_full();
            self.entries.insert(pos, Entry::new(stage, now, seq));
            true
        };
        let shown = stage == StreamChunkStage::Shown;
        let fifo = if shown {
            &mut self.shown_fifo
        } else {
            &mut self.active_fifo
        };
        push_and_compact(fifo, &self.entries, shown, seq, pos);
        if changed {
            self.push_event(StreamDiagEvent::Stage(pos, stage));
        }
    }

    /// 强制重取会清掉上层记录。重复地形仍要回报当前阶段，保留原来的进入时间。
    pub(super) fn repeat_installed(&mut self, pos: ChunkPos) -> bool {
        let Some(stage) = self.entries.get(&pos).map(|e| e.stage) else {
            return false;
        };
        use StreamChunkStage::*;
        if matches!(stage, WaitLight | WaitMesh | WaitUpload | Shown) {
            self.push_event(StreamDiagEvent::Stage(pos, stage));
            return true;
        }
        false
    }

    #[inline]
    pub(in crate::streamer) fn remove(&mut self, pos: ChunkPos) {
        if !self.enabled {
            return;
        }
        self.entries.remove(&pos);
        self.push_event(StreamDiagEvent::Removed(pos));
    }

    pub(in crate::streamer) fn info(&self, pos: ChunkPos, now: Instant) -> ChunkStageInfo {
        let Some(e) = self.entries.get(&pos) else {
            return ChunkStageInfo::unrequested(pos);
        };
        let stuck_us = now.saturating_duration_since(e.entered_at).as_micros() as u64;
        let total_us = now.saturating_duration_since(e.first_at).as_micros() as u64;
        let mut steps_us = e.steps_us;
        steps_us[e.stage.index()] = Some(
            steps_us[e.stage.index()]
                .unwrap_or(0)
                .saturating_add(stuck_us),
        );
        ChunkStageInfo {
            pos,
            stage: e.stage,
            stuck_us,
            total_us,
            steps_us,
        }
    }
}
