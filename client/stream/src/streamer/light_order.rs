//! 本帧光照候选的访问顺序。编辑项从头看，加载项从上次停下的绝对位置继续。

use mw_coord::Coord;
use mw_world::ChunkPos;
use std::cmp::Reverse;
#[cfg(test)]
use std::collections::BTreeSet;

/// 各组内按加权水平距离、高度降序、坐标升序取出，坐标能打破所有平局。
type Rank = (i64, Reverse<Coord>, ChunkPos);

/// 首段容得下通常要扫的 192 个受阻候选，以及少量能立即算完的区块。
const FIRST: usize = 256;

/// 按反序存放，优先级最高的从尾部取。只排即将访问的一段，取完再排下一段。
struct Batch {
    ranks: Vec<Reverse<Rank>>,
    ready: usize,
    width: usize,
}

impl Batch {
    fn new(mut ranks: Vec<Reverse<Rank>>, skip: usize) -> Self {
        let keep = ranks.len() - skip;
        if skip > 0 && keep > 0 {
            // 跳过上轮已经检查的前缀，只保留优先级较低的 keep 项。
            ranks.select_nth_unstable(keep);
        }
        ranks.truncate(keep);
        let mut batch = Self {
            ranks,
            ready: 0,
            width: FIRST,
        };
        batch.refill();
        batch
    }

    fn refill(&mut self) {
        let n = self.ranks.len();
        let start = if n > self.width * 2 {
            let split = n - self.width;
            self.ranks.select_nth_unstable(split);
            // 一帧能扫完多段时逐步放宽，避免为每 256 项都重新划分整个剩余队列。
            self.width *= 4;
            split
        } else {
            0
        };
        self.ranks[start..].sort_unstable();
        self.ready = n - start;
    }
}

impl Iterator for Batch {
    type Item = ChunkPos;

    fn next(&mut self) -> Option<ChunkPos> {
        if self.ready == 0 {
            if self.ranks.is_empty() {
                return None;
            }
            self.refill();
        }
        self.ready -= 1;
        let Reverse((_, _, pos)) = self.ranks.pop()?;
        Some(pos)
    }
}

pub(super) struct LightOrder {
    pub(super) edited: usize,
    pub(super) resume: usize,
    edits: Batch,
    loads: Batch,
}

impl LightOrder {
    /// 只在本帧取一次键。下一帧视线、中心和编辑状态都可能变化。
    pub(super) fn new(
        waiting: impl ExactSizeIterator<Item = ChunkPos>,
        cursor: usize,
        key: impl Fn(ChunkPos) -> (bool, i64, Reverse<Coord>, ChunkPos),
    ) -> Self {
        let mut edits = Vec::new();
        let total = waiting.len();
        let mut loads = Vec::with_capacity(total);
        for pos in waiting {
            let (loading, distance, height, at) = key(pos);
            let group = if loading { &mut loads } else { &mut edits };
            group.push(Reverse((distance, height, at)));
        }
        let edited = edits.len();
        let resume = cursor.clamp(edited, total);
        Self {
            edited,
            resume,
            edits: Batch::new(edits, 0),
            loads: Batch::new(loads, resume - edited),
        }
    }

    /// 返回完整排序中的下标，扫描预算耗尽时可直接留给下一帧。
    pub(super) fn turn(self) -> impl Iterator<Item = (usize, ChunkPos)> {
        self.edits
            .enumerate()
            .chain((self.resume..).zip(self.loads))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 重放完整排序的旧逻辑，逐项核对绝对下标和坐标，包含末尾的空轮。
    fn compare(
        waiting: &BTreeSet<ChunkPos>,
        cursor: usize,
        key: impl Fn(ChunkPos) -> (bool, i64, Reverse<Coord>, ChunkPos),
    ) {
        let mut list: Vec<_> = waiting.iter().copied().collect();
        list.sort_by_cached_key(|&p| key(p));
        let edited = list.partition_point(|&p| !key(p).0);
        let resume = cursor.clamp(edited, list.len());
        let order = LightOrder::new(waiting.iter().copied(), cursor, key);
        assert_eq!((order.edited, order.resume), (edited, resume));
        let mut turn = order.turn();
        for i in (0..edited).chain(resume..list.len()) {
            assert_eq!(turn.next(), Some((i, list[i])), "上轮游标 {cursor}");
        }
        assert_eq!(turn.next(), None);
    }

    #[test]
    fn empty_single_and_mixed_batches_match_full_sort_across_the_cutoff() {
        for size in [0, 1, 17, 511, 512, 513, 3209] {
            let waiting: BTreeSet<_> = (0..size).map(|x| ChunkPos::new(x, 0, 0)).collect();
            for cursor in [0, 1, 192, 256, 257, waiting.len(), usize::MAX] {
                for edits in [0, 1, size] {
                    compare(&waiting, cursor, |p| (p.x >= edits, 0, Reverse(p.y), p));
                }
            }
        }
    }

    #[test]
    fn turning_and_changing_edit_counts_preserve_absolute_ranks() {
        let center = ChunkPos::new(5_000_000_000, 0, -5_000_000_000);
        let mut waiting = BTreeSet::new();
        for x in -8..=8 {
            for z in -8..=8 {
                for y in -2..=2 {
                    waiting.insert(center.offset([x, y, z]));
                }
            }
        }
        // 同一游标前的编辑项增多、减少。大量同距项仍须按高度、坐标定序。
        for (facing, cutoff) in [(1, -2), (-1, -2), (-1, 1), (0, -1), (1, 3)] {
            for cursor in [0, 481, waiting.len() - 1, usize::MAX] {
                compare(&waiting, cursor, |p| {
                    let (dx, dz) = (p.x - center.x, p.z - center.z);
                    let weight = if dx * facing < 0 { 4 } else { 1 };
                    let distance = (dx * dx + dz * dz) * weight;
                    (p.y >= cutoff, distance, Reverse(p.y), p)
                });
            }
        }
    }

    #[test]
    fn blocked_prefix_is_skipped_but_edits_are_checked_again() {
        let waiting: BTreeSet<_> = (0..600).map(|x| ChunkPos::new(x, 0, 0)).collect();
        let edit = ChunkPos::new(599, 0, 0);
        let key = |p: ChunkPos| (p != edit, p.x * p.x, Reverse(p.y), p);
        let mut turn = LightOrder::new(waiting.iter().copied(), 0, key).turn();
        assert_eq!(turn.next(), Some((0, edit)));
        // 连续 192 个加载项都在等光照，扫描预算在检查下一项之前耗尽。
        let (cursor, next) = turn.nth(192).unwrap();
        assert_eq!((cursor, next), (193, ChunkPos::new(192, 0, 0)));
        let mut resumed = LightOrder::new(waiting.iter().copied(), cursor, key).turn();
        assert_eq!(resumed.next(), Some((0, edit)));
        assert_eq!(resumed.next(), Some((cursor, next)));
    }
}
