//! 待网格化区块的二叉堆队列：记录建堆中心，跨区块时重建，配合集合去重。

use mw_world::ChunkPos;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// 维护待网格化区块集合及其按距 `heap_center` 升序排列的最小堆。
pub(super) struct MeshQueue {
    set: HashSet<ChunkPos>,
    heap: BinaryHeap<Reverse<(i64, ChunkPos)>>,
    heap_center: ChunkPos,
}

impl MeshQueue {
    pub(super) fn new(center: ChunkPos) -> Self {
        Self {
            set: HashSet::new(),
            heap: BinaryHeap::new(),
            heap_center: center,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.set.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// 跨区块时按新中心重建堆，并顺带清掉懒删除的旧项。
    pub(super) fn ensure_center(&mut self, center: ChunkPos) {
        if center == self.heap_center {
            return;
        }
        self.heap_center = center;
        self.heap.clear();
        self.heap.reserve(self.set.len());
        for &pos in &self.set {
            self.heap.push(Reverse((pos.dist_sq(center), pos)));
        }
    }

    pub(super) fn insert(&mut self, pos: ChunkPos) {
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

    /// O(1) 懒删除；下次 `pop` 或重建堆时丢弃失效项。
    pub(super) fn remove(&mut self, pos: &ChunkPos) {
        self.set.remove(pos);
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
