//! 待网格化区块的二叉堆队列：记录建堆中心，跨区块时重建，配合集合去重。

use mw_world::ChunkPos;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::time::{Duration, Instant};

/// 高频更新时，同一批未就绪区块隔一次再试。间隔已经够长的正常帧不用等。
const RETRY_GAP: Duration = Duration::from_millis(2);

/// 维护待网格化区块集合及其按距 `heap_center` 升序排列的最小堆。
pub(super) struct MeshQueue {
    set: HashSet<ChunkPos>,
    heap: BinaryHeap<Reverse<(i64, ChunkPos)>>,
    heap_center: ChunkPos,
    /// 看过、暂时还不能建的区块。仍算在队里，[`Self::recall`] 之前不再弹出。
    parked: Vec<ChunkPos>,
    /// 上一轮未就绪、短暂等候的区块。与 `set` 不重叠，重新标脏时立即回堆。
    waiting: HashSet<ChunkPos>,
    /// 等整批换上的区块仍算排队，但无需每帧重新出堆、入堆。
    held: HashSet<ChunkPos>,
    retry_at: Instant,
}

impl MeshQueue {
    pub(super) fn new(center: ChunkPos) -> Self {
        Self {
            set: HashSet::new(),
            heap: BinaryHeap::new(),
            heap_center: center,
            parked: Vec::new(),
            waiting: HashSet::new(),
            held: HashSet::new(),
            retry_at: Instant::now(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.set.len() + self.waiting.len() + self.held.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.set.is_empty() && self.waiting.is_empty() && self.held.is_empty()
    }

    pub(super) fn contains(&self, pos: &ChunkPos) -> bool {
        self.set.contains(pos) || self.waiting.contains(pos) || self.held.contains(pos)
    }

    /// 跨区块时按新中心重建堆，并顺带清掉懒删除的旧项。
    pub(super) fn ensure_center(&mut self, center: ChunkPos) {
        if center == self.heap_center {
            return;
        }
        self.heap_center = center;
        self.heap.clear();
        self.parked.clear();
        self.set.extend(self.waiting.drain());
        self.heap.reserve(self.set.len());
        for &pos in &self.set {
            self.heap.push(Reverse((pos.dist_sq(center), pos)));
        }
    }

    pub(super) fn insert(&mut self, pos: ChunkPos) {
        if self.held.contains(&pos) {
            return;
        }
        self.waiting.remove(&pos);
        if self.set.insert(pos) {
            self.heap
                .push(Reverse((pos.dist_sq(self.heap_center), pos)));
        }
    }

    pub(super) fn extend(&mut self, iter: impl IntoIterator<Item = ChunkPos>) {
        for pos in iter {
            self.insert(pos);
        }
    }

    /// 把刚弹出、还不能建的区块放回队里，但先不再弹出，下一帧接着往远处看。
    pub(super) fn park(&mut self, pos: ChunkPos) {
        if self.set.insert(pos) {
            self.parked.push(pos);
        }
    }

    /// 搁置的重新参加排队，从最近处看起。
    pub(super) fn recall(&mut self) {
        for pos in self.parked.drain(..) {
            if self.set.contains(&pos) {
                self.heap
                    .push(Reverse((pos.dist_sq(self.heap_center), pos)));
            }
        }
    }

    fn retry(&mut self) {
        if self.waiting.is_empty() {
            return;
        }
        for pos in self.waiting.drain() {
            self.set.insert(pos);
            self.heap
                .push(Reverse((pos.dist_sq(self.heap_center), pos)));
        }
    }

    /// 玩家操作不等下一轮。普通候选在低更新频率下仍然每帧重试。
    pub(super) fn begin_scan(&mut self, now: Instant, interactive: bool) {
        if interactive {
            self.recall();
        }
        if interactive || now >= self.retry_at {
            self.retry();
        }
    }

    /// 上次等候的区块最多跳过这一次，下一帧一定重新参加排序。若本轮还没扫完，
    /// 仍按原有续扫次序搁置本轮看过的区块，避免反复从最近处开始。
    pub(super) fn end_scan(&mut self, now: Instant, unready: Vec<ChunkPos>, resume: bool) {
        self.retry();
        if resume {
            for pos in unready {
                self.park(pos);
            }
        } else {
            self.recall();
            self.waiting.extend(unready);
            self.retry_at = now + RETRY_GAP;
        }
    }

    /// O(1) 懒删除；下次 `pop` 或重建堆时丢弃失效项。
    pub(super) fn remove(&mut self, pos: &ChunkPos) {
        self.set.remove(pos);
        self.waiting.remove(pos);
        self.held.remove(pos);
    }

    /// 从堆里取出来后发现还在等整批换上。新变更与旧请求合并。
    pub(super) fn hold(&mut self, pos: ChunkPos) {
        self.held.insert(pos);
    }

    pub(super) fn release(&mut self) {
        for pos in self.held.drain() {
            self.set.insert(pos);
            self.heap
                .push(Reverse((pos.dist_sq(self.heap_center), pos)));
        }
    }

    /// 弹出距 `heap_center` 最近的待网格化区块。
    pub(super) fn pop(&mut self) -> Option<ChunkPos> {
        while let Some(Reverse((_, pos))) = self.heap.pop() {
            if self.set.remove(&pos) {
                return Some(pos);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilds_heap_and_pops_nearest_after_center_move() {
        let mut q = MeshQueue::new(ChunkPos::new(0, 0, 0));
        let near_old = ChunkPos::new(1, 0, 0);
        let mid = ChunkPos::new(5, 0, 0);
        let near_new = ChunkPos::new(10, 0, 0);
        q.extend([near_old, mid, near_new]);
        q.remove(&mid);
        // 移至 (9, 0, 0) 后，堆必须按新中心重建且丢弃懒删除的 mid。
        q.ensure_center(ChunkPos::new(9, 0, 0));
        assert_eq!(q.len(), 2);
        assert_eq!(q.pop(), Some(near_new));
        assert_eq!(q.pop(), Some(near_old));
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn parked_chunks_stay_queued_and_come_back_nearest_first() {
        let at = |x| ChunkPos::new(x, 0, 0);
        let mut q = MeshQueue::new(at(0));
        q.extend([at(1), at(2), at(3)]);
        let first = q.pop().unwrap();
        q.park(first);
        assert!(q.contains(&at(1)) && q.len() == 3);
        q.insert(at(1)); // 又脏了一次，不会多出一份。
        assert_eq!(q.pop(), Some(at(2)), "接着看远一点的");
        q.recall();
        assert_eq!(
            [q.pop(), q.pop(), q.pop()],
            [Some(at(1)), Some(at(3)), None]
        );
        // 搁置期间撤掉的不再回来；换了中心时搁置的也重新排。
        q.extend([at(4), at(5)]);
        q.pop().into_iter().for_each(|p| q.park(p));
        q.remove(&at(4));
        q.recall();
        assert_eq!(q.pop(), Some(at(5)));
        q.park(at(5));
        q.ensure_center(at(9));
        assert_eq!([q.pop(), q.pop()], [Some(at(5)), None]);
    }

    #[test]
    fn repeated_misses_skip_at_most_one_fast_update() {
        let p = ChunkPos::new(-4_000_000_000, 9, 0);
        let other = p.offset([1, 0, 0]);
        let mut q = MeshQueue::new(p);
        let t = Instant::now();
        q.end_scan(t, vec![p], false);
        assert_eq!(q.len(), 1);
        assert!(q.contains(&p) && !q.is_empty());
        q.insert(other);
        q.begin_scan(t, false);
        assert_eq!(q.pop(), Some(other));
        assert_eq!(q.pop(), None);
        // 时间不推进也不能一直搁置同一批。
        q.end_scan(t, vec![other], false);
        q.begin_scan(t, false);
        assert_eq!(q.pop(), Some(p));
        assert_eq!(q.pop(), None);
        q.end_scan(t, vec![p], false);
        // 间隔够长时下一次就能重试，仍按距离排序。
        q.begin_scan(t + RETRY_GAP, false);
        assert_eq!([q.pop(), q.pop()], [Some(p), Some(other)]);
        assert!(q.is_empty());
    }

    #[test]
    fn a_dirty_chunk_reenters_immediately_and_an_unloaded_one_stays_out() {
        let at = |x| ChunkPos::new(x, 0, 0);
        let mut q = MeshQueue::new(at(0));
        let t = Instant::now();
        q.end_scan(t, vec![at(1), at(2), at(3), at(4)], false);
        q.remove(&at(1));
        q.remove(&at(2));
        q.extend([at(2), at(3), at(3)]);
        q.begin_scan(t, false);
        assert_eq!(q.len(), 3);
        assert_eq!(
            [q.pop(), q.pop(), q.pop()],
            [Some(at(2)), Some(at(3)), None]
        );
        q.ensure_center(at(5));
        assert_eq!(q.pop(), Some(at(4)));
        q.end_scan(t, Vec::new(), false);
        assert!(q.is_empty());
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn continuing_a_scan_still_reaches_far_chunks_and_edits_wake_everyone() {
        let at = |x| ChunkPos::new(x, 0, 0);
        let mut q = MeshQueue::new(at(0));
        let t = Instant::now();
        q.insert(at(9));
        q.end_scan(t, vec![at(1)], true);
        q.begin_scan(t + RETRY_GAP, false);
        assert_eq!(q.pop(), Some(at(9)));
        assert_eq!(q.pop(), None);
        q.end_scan(t + RETRY_GAP, vec![at(9)], false);
        q.begin_scan(t + RETRY_GAP, true);
        assert_eq!([q.pop(), q.pop()], [Some(at(1)), Some(at(9))]);
        assert!(q.is_empty());
    }

    #[test]
    fn a_held_chunk_only_requeues_on_release() {
        let [a, b] = [1, 2].map(|x| ChunkPos::new(x, 0, 0));
        let mut q = MeshQueue::new(a);
        q.hold(a);
        q.hold(b);
        q.insert(b);
        q.ensure_center(b);
        q.begin_scan(Instant::now(), true);
        assert_eq!(q.pop(), None);
        assert_eq!(q.len(), 2);
        q.remove(&a);
        q.release();
        assert_eq!(q.pop(), Some(b));
        assert!(q.is_empty());
    }
}
