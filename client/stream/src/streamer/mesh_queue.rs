//! 待网格化区块队列。位置决定初始优先级，等候时间跨帧和重排保留。

use super::motion::ViewPriority;
use mw_world::ChunkPos;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::time::{Duration, Instant};

/// 高频更新时，同一批未就绪区块隔一次再试。间隔已经够长的正常帧不用等。
const RETRY_GAP: Duration = Duration::from_millis(2);
/// 距离导致的优先级差最多抵得上这么多轮扫描。
const MAX_DISTANCE_DELAY: u64 = 256;

#[derive(Clone, Copy)]
pub(super) struct PendingMesh {
    pub(super) pos: ChunkPos,
    since: u64,
}

type Rank = Reverse<(u64, u64, ChunkPos, u64)>;

pub(super) struct MeshQueue {
    set: HashMap<ChunkPos, u64>,
    heap: BinaryHeap<Rank>,
    priority: ViewPriority,
    frame: u64,
    /// 看过、暂时还不能建的区块。仍算在队里，召回之前不再弹出。
    parked: Vec<ChunkPos>,
    /// 上一轮未就绪、短暂等候的区块。重新标脏时立即回堆。
    waiting: HashMap<ChunkPos, u64>,
    /// 等整批换上的区块仍算排队，无需每帧重新出堆、入堆。
    held: HashMap<ChunkPos, u64>,
    retry_at: Instant,
}

fn rank(priority: ViewPriority, pos: ChunkPos, since: u64) -> Rank {
    let distance = priority.distance(pos);
    let due = since.saturating_add(distance.min(MAX_DISTANCE_DELAY));
    Reverse((due, distance, pos, since))
}

impl MeshQueue {
    pub(super) fn new(center: ChunkPos) -> Self {
        Self {
            set: HashMap::new(),
            heap: BinaryHeap::new(),
            priority: ViewPriority::new(center, [0; 3]),
            frame: 0,
            parked: Vec::new(),
            waiting: HashMap::new(),
            held: HashMap::new(),
            retry_at: Instant::now(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.set.len() + self.waiting.len() + self.held.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(super) fn contains(&self, pos: &ChunkPos) -> bool {
        self.set.contains_key(pos) || self.waiting.contains_key(pos) || self.held.contains_key(pos)
    }

    /// 跨区块或改变前瞻时重建堆，并顺带清掉懒删除的旧项。
    pub(super) fn ensure_priority(&mut self, priority: ViewPriority) {
        if priority == self.priority {
            return;
        }
        self.priority = priority;
        self.heap.clear();
        self.parked.clear();
        self.set.extend(self.waiting.drain());
        self.heap.extend(
            self.set
                .iter()
                .map(|(&pos, &since)| rank(priority, pos, since)),
        );
    }

    pub(super) fn insert(&mut self, pos: ChunkPos) {
        if self.held.contains_key(&pos) {
            return;
        }
        let since = self.waiting.remove(&pos).unwrap_or(self.frame);
        self.push(PendingMesh { pos, since });
    }

    pub(super) fn extend(&mut self, iter: impl IntoIterator<Item = ChunkPos>) {
        for pos in iter {
            self.insert(pos);
        }
    }

    pub(super) fn requeue(&mut self, deferred: Vec<PendingMesh>) {
        for entry in deferred {
            self.push(entry);
        }
    }

    fn push(&mut self, entry: PendingMesh) {
        if self.record(entry) {
            self.heap.push(rank(self.priority, entry.pos, entry.since));
        }
    }

    fn record(&mut self, entry: PendingMesh) -> bool {
        let std::collections::hash_map::Entry::Vacant(slot) = self.set.entry(entry.pos) else {
            return false;
        };
        slot.insert(entry.since);
        true
    }

    /// 先搁置刚取出的候选，下一帧接着看后面的任务。
    pub(super) fn park(&mut self, entry: PendingMesh) {
        if self.record(entry) {
            self.parked.push(entry.pos);
        }
    }

    /// 搁置的重新按现有优先级参加排队。
    pub(super) fn recall(&mut self) {
        for pos in self.parked.drain(..) {
            if let Some(&since) = self.set.get(&pos) {
                self.heap.push(rank(self.priority, pos, since));
            }
        }
    }

    fn retry(&mut self) {
        for (pos, since) in self.waiting.drain() {
            self.set.insert(pos, since);
            self.heap.push(rank(self.priority, pos, since));
        }
    }

    /// 玩家操作不等下一轮。普通候选在低更新频率下仍然每帧重试。
    pub(super) fn begin_scan(&mut self, now: Instant, interactive: bool) {
        self.frame += 1;
        if interactive {
            self.recall();
        }
        if interactive || now >= self.retry_at {
            self.retry();
        }
    }

    /// 上次等候的区块最多跳过这一次。若本轮还没扫完，先搁置本轮看过的区块，
    /// 下一轮接着检查剩余区块。
    pub(super) fn end_scan(&mut self, now: Instant, unready: Vec<PendingMesh>, resume: bool) {
        self.retry();
        if resume {
            for entry in unready {
                self.park(entry);
            }
        } else {
            self.recall();
            self.waiting
                .extend(unready.into_iter().map(|entry| (entry.pos, entry.since)));
            self.retry_at = now + RETRY_GAP;
        }
    }

    /// 懒删除堆项，下次弹出或重建时清掉。
    pub(super) fn remove(&mut self, pos: &ChunkPos) {
        self.set.remove(pos);
        self.waiting.remove(pos);
        self.held.remove(pos);
    }

    /// 先等整批换上，后续对同一位置的标脏会合并。
    pub(super) fn hold(&mut self, entry: PendingMesh) {
        self.held.insert(entry.pos, entry.since);
    }

    pub(super) fn release(&mut self) {
        for (pos, since) in self.held.drain() {
            self.set.insert(pos, since);
            self.heap.push(rank(self.priority, pos, since));
        }
    }

    pub(super) fn pop_candidate(&mut self) -> Option<PendingMesh> {
        while let Some(Reverse((_, _, pos, since))) = self.heap.pop() {
            if self.set.get(&pos) == Some(&since) {
                self.set.remove(&pos);
                return Some(PendingMesh { pos, since });
            }
        }
        None
    }

    #[cfg(test)]
    pub(super) fn pop(&mut self) -> Option<ChunkPos> {
        self.pop_candidate().map(|entry| entry.pos)
    }
}

#[cfg(test)]
mod tests;
