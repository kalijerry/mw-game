//! `ChunkDiag` 内部存储：三桶惰性 FIFO 均摊 `O(1)` 淘汰与待处理集合。

use mw_optrace::chunks::{ChunkRecord, ChunkStage};
use mw_world::ChunkPos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::MAX_TRACKED;
/// 每个阶段在结构体里保存耗时。
const STAGES: usize = ChunkStage::ALL.len();
/// 单条淘汰队列超过容量上限的两倍时原地压实，避免过期条目累积。
const COMPACT_LIMIT: usize = MAX_TRACKED * 2;

const BUCKET_SHOWN: u8 = 0;
const BUCKET_ACTIVE: u8 = 1;
const BUCKET_FAILED: u8 = 2;

#[inline]
const fn bucket_of(stage: ChunkStage) -> u8 {
    match stage {
        ChunkStage::Shown => BUCKET_SHOWN,
        ChunkStage::Failed => BUCKET_FAILED,
        _ => BUCKET_ACTIVE,
    }
}

#[inline]
const fn is_pending(stage: ChunkStage) -> bool {
    !matches!(stage, ChunkStage::Shown | ChunkStage::Unrequested)
}

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub(super) stage: ChunkStage,
    pub(super) first_at: Instant,
    pub(super) entered_at: Instant,
    pub(super) steps_us: [Option<u64>; STAGES],
    pub(super) reason: Option<Box<str>>,
    pub(super) seq: u64,
}

impl Entry {
    fn new(stage: ChunkStage, now: Instant, seq: u64, reason: Option<&str>) -> Self {
        Self {
            stage,
            first_at: now,
            entered_at: now,
            steps_us: [None; STAGES],
            reason: reason.map(Box::from),
            seq,
        }
    }

    fn transition(&mut self, stage: ChunkStage, now: Instant, seq: u64, reason: Option<&str>) {
        if self.stage != stage {
            let spent = now.saturating_duration_since(self.entered_at).as_micros() as u64;
            let slot = &mut self.steps_us[self.stage.index()];
            *slot = Some(slot.unwrap_or(0).saturating_add(spent));
            self.stage = stage;
            self.entered_at = now;
        }
        self.seq = seq;
        if let Some(why) = reason {
            self.reason = Some(Box::from(why));
        } else if stage == ChunkStage::Received || stage == ChunkStage::Shown {
            self.reason = None;
        }
    }

    pub(super) fn to_record(&self, pos: ChunkPos, now: Instant) -> ChunkRecord {
        let stuck_us = now.saturating_duration_since(self.entered_at).as_micros() as u64;
        let total_us = now.saturating_duration_since(self.first_at).as_micros() as u64;
        let mut steps_us = self.steps_us;
        steps_us[self.stage.index()] = Some(
            steps_us[self.stage.index()]
                .unwrap_or(0)
                .saturating_add(stuck_us),
        );
        ChunkRecord {
            pos: [pos.x, pos.y, pos.z],
            stage: self.stage,
            stuck_us,
            total_us,
            steps_us,
            reason: self.reason.as_deref().unwrap_or_default().to_owned(),
        }
    }
}

pub(super) struct Inner {
    pub(super) started: Instant,
    pub(super) start_unix_ms: u64,
    next_seq: u64,
    pub(super) center: ChunkPos,
    pub(super) entries: HashMap<ChunkPos, Entry>,
    pub(super) pending: HashSet<ChunkPos>,
    shown_fifo: VecDeque<(u64, ChunkPos)>,
    active_fifo: VecDeque<(u64, ChunkPos)>,
    failed_fifo: VecDeque<(u64, ChunkPos)>,
}

impl Default for Inner {
    fn default() -> Self {
        let start_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        Self {
            started: Instant::now(),
            start_unix_ms,
            next_seq: 0,
            center: ChunkPos::new(0, 0, 0),
            entries: HashMap::new(),
            pending: HashSet::new(),
            shown_fifo: VecDeque::new(),
            active_fifo: VecDeque::new(),
            failed_fifo: VecDeque::new(),
        }
    }
}

fn pop_valid(
    fifo: &mut VecDeque<(u64, ChunkPos)>,
    entries: &HashMap<ChunkPos, Entry>,
    bucket: u8,
) -> Option<ChunkPos> {
    while let Some((seq, pos)) = fifo.pop_front() {
        if entries
            .get(&pos)
            .is_some_and(|e| e.seq == seq && bucket_of(e.stage) == bucket)
        {
            return Some(pos);
        }
    }
    None
}

fn push_and_compact(
    fifo: &mut VecDeque<(u64, ChunkPos)>,
    entries: &HashMap<ChunkPos, Entry>,
    bucket: u8,
    seq: u64,
    pos: ChunkPos,
) {
    fifo.push_back((seq, pos));
    if fifo.len() > COMPACT_LIMIT {
        fifo.retain(|(s, p)| {
            entries
                .get(p)
                .is_some_and(|e| e.seq == *s && bucket_of(e.stage) == bucket)
        });
    }
}

impl Inner {
    fn evict_oldest_if_full(&mut self) {
        while self.entries.len() >= MAX_TRACKED {
            let victim = pop_valid(&mut self.shown_fifo, &self.entries, BUCKET_SHOWN)
                .or_else(|| pop_valid(&mut self.active_fifo, &self.entries, BUCKET_ACTIVE))
                .or_else(|| pop_valid(&mut self.failed_fifo, &self.entries, BUCKET_FAILED));
            let Some(pos) = victim else {
                break;
            };
            self.entries.remove(&pos);
            self.pending.remove(&pos);
        }
    }

    fn push_fifo(&mut self, pos: ChunkPos, stage: ChunkStage, seq: u64) {
        let bucket = bucket_of(stage);
        let fifo = match bucket {
            BUCKET_SHOWN => &mut self.shown_fifo,
            BUCKET_FAILED => &mut self.failed_fifo,
            _ => &mut self.active_fifo,
        };
        push_and_compact(fifo, &self.entries, bucket, seq, pos);
    }

    pub(super) fn record(&mut self, pos: ChunkPos, stage: ChunkStage, reason: Option<&str>) {
        let now = Instant::now();
        self.next_seq = self.next_seq.wrapping_add(1);
        let seq = self.next_seq;
        if let Some(entry) = self.entries.get_mut(&pos) {
            entry.transition(stage, now, seq, reason);
        } else {
            self.evict_oldest_if_full();
            self.entries
                .insert(pos, Entry::new(stage, now, seq, reason));
        }
        if is_pending(stage) {
            self.pending.insert(pos);
        } else {
            self.pending.remove(&pos);
        }
        self.push_fifo(pos, stage, seq);
    }

    pub(super) fn remove(&mut self, pos: ChunkPos) {
        self.entries.remove(&pos);
        self.pending.remove(&pos);
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
        self.shown_fifo.clear();
        self.active_fifo.clear();
        self.failed_fifo.clear();
        self.next_seq = 0;
    }
}
