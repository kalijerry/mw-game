//! `ChunkDiag` 内部存储：按阶段分队，淘汰时按最新中心保护身边的区块。

use mw_optrace::chunks::{ChunkRecord, ChunkStage};
use mw_world::ChunkPos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::MAX_TRACKED;
/// 每个阶段在结构体里保存耗时。
const STAGES: usize = ChunkStage::ALL.len();
/// 单条淘汰队列超过容量上限的两倍时原地压实，避免过期条目累积。
const COMPACT_LIMIT: usize = MAX_TRACKED * 2;

const BUCKET_SHOWN: usize = 0;
const BUCKET_ACTIVE: usize = 1;
const BUCKET_FAILED: usize = 2;

#[inline]
const fn bucket_of(stage: ChunkStage) -> usize {
    match stage {
        ChunkStage::Shown | ChunkStage::Unrequested => BUCKET_SHOWN,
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
    queues: [VecDeque<(u64, ChunkPos)>; 3],
    // 淘汰时遇到的近处记录暂时出队，换中心后再参与竞争。至多 9³ 个坐标。
    protected: HashSet<ChunkPos>,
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
            queues: Default::default(),
            protected: HashSet::new(),
        }
    }
}

impl Inner {
    pub(super) fn set_center(&mut self, center: ChunkPos) {
        if self.center == center {
            return;
        }
        self.center = center;
        // 不扫整张表。新进入保护范围的坐标等到出队时再判定。
        let mut previous = std::mem::take(&mut self.protected);
        for pos in previous.drain() {
            let entry = &self.entries[&pos];
            self.push_fifo(pos, entry.stage, entry.seq);
        }
        self.protected = previous;
    }

    fn near(&self, p: ChunkPos) -> bool {
        p.x.abs_diff(self.center.x) <= 4
            && p.z.abs_diff(self.center.z) <= 4
            && p.y.abs_diff(self.center.y) <= 4
    }

    fn admit(&mut self, incoming: ChunkPos, stage: ChunkStage) -> bool {
        if self.entries.len() < MAX_TRACKED {
            return true;
        }
        // 远处已显示的记录不能挤掉在途或失败。近处最多占 729 格，必有远处可腾出。
        let last = if self.near(incoming) {
            BUCKET_FAILED
        } else {
            bucket_of(stage)
        };
        for bucket in BUCKET_SHOWN..=last {
            while let Some((seq, pos)) = self.queues[bucket].pop_front() {
                if self.entries.get(&pos).is_none_or(|e| e.seq != seq) {
                    continue;
                }
                if self.near(pos) {
                    self.protected.insert(pos);
                    continue;
                }
                self.remove(pos);
                return true;
            }
        }
        false
    }

    fn push_fifo(&mut self, pos: ChunkPos, stage: ChunkStage, seq: u64) {
        if self.protected.contains(&pos) {
            return;
        }
        let fifo = &mut self.queues[bucket_of(stage)];
        fifo.push_back((seq, pos));
        if fifo.len() > COMPACT_LIMIT {
            fifo.retain(|(s, p)| self.entries.get(p).is_some_and(|e| e.seq == *s));
        }
    }

    pub(super) fn record(&mut self, pos: ChunkPos, stage: ChunkStage, reason: Option<&str>) {
        let now = Instant::now();
        self.next_seq = self.next_seq.wrapping_add(1);
        let seq = self.next_seq;
        if let Some(entry) = self.entries.get_mut(&pos) {
            // 在途的重复批次可能晚于安装、上传到达。卸载或强制重取会先移除旧记录。
            if matches!(stage, ChunkStage::Requested | ChunkStage::Received)
                && matches!(
                    entry.stage,
                    ChunkStage::Received
                        | ChunkStage::WaitLight
                        | ChunkStage::WaitMesh
                        | ChunkStage::WaitUpload
                        | ChunkStage::Shown
                )
            {
                return;
            }
            if entry.stage == stage && reason.is_none() {
                return;
            }
            entry.transition(stage, now, seq, reason);
        } else {
            if !self.admit(pos, stage) {
                return;
            }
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
        self.protected.remove(&pos);
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
        self.protected.clear();
        self.queues.iter_mut().for_each(VecDeque::clear);
        self.next_seq = 0;
    }
}
