//! 控制器的空间索引：每个区块记着哪些控制器的检查范围碰得到它。
//!
//! 登记时把控制器写进它范围盒相交的每个区块，因此“某格变了”和“某区块到了”都只需查一个桶，
//! 代价只和附近的控制器数量有关。

use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use std::collections::HashMap;

/// 桶里的一项：控制器位置与它的检查半径。
type Entry = (BlockPos, i32);

/// 区块到控制器的反向索引。只按键查询，从不遍历整张表，散列顺序不会影响结果。
#[derive(Default)]
pub(crate) struct ReachIndex(HashMap<ChunkPos, Vec<Entry>>);

/// 以 `c` 为中心、半径 `r` 的方盒碰到的全部区块。
fn touched(c: BlockPos, r: i32) -> impl Iterator<Item = ChunkPos> {
    let span = move |v: i32| {
        let chunk = |v: i32| v.div_euclid(CHUNK_SIZE);
        chunk(v.saturating_sub(r))..=chunk(v.saturating_add(r))
    };
    span(c.x).flat_map(move |x| {
        span(c.y).flat_map(move |y| span(c.z).map(move |z| ChunkPos::new(x, y, z)))
    })
}

impl ReachIndex {
    /// 登记一个控制器。同一位置不得重复登记。
    pub(crate) fn insert(&mut self, c: BlockPos, reach: i32) {
        for chunk in touched(c, reach) {
            self.0.entry(chunk).or_default().push((c, reach));
        }
    }

    /// 撤掉一个控制器，`reach` 与登记时相同。空桶一并删除。
    pub(crate) fn remove(&mut self, c: BlockPos, reach: i32) {
        for chunk in touched(c, reach) {
            if let Some(bucket) = self.0.get_mut(&chunk) {
                bucket.retain(|e| e.0 != c);
                if bucket.is_empty() {
                    self.0.remove(&chunk);
                }
            }
        }
    }

    /// 检查范围包含 `pos` 的控制器，顺序不定。
    pub(crate) fn reaching(&self, pos: BlockPos) -> impl Iterator<Item = BlockPos> + '_ {
        let near = move |a: i32, b: i32, r: i32| a.abs_diff(b) <= r as u32;
        self.touching(pos.chunk())
            .filter(move |&(c, r)| {
                near(pos.x, c.x, r) && near(pos.y, c.y, r) && near(pos.z, c.z, r)
            })
            .map(|(c, _)| c)
    }

    /// 检查范围碰到 `chunk` 的控制器及其半径，顺序不定。
    pub(crate) fn touching(&self, chunk: ChunkPos) -> impl Iterator<Item = Entry> + '_ {
        self.0.get(&chunk).into_iter().flatten().copied()
    }

    /// 有没有控制器的检查范围碰到 `chunk`。
    pub(crate) fn touches(&self, chunk: ChunkPos) -> bool {
        self.0.contains_key(&chunk)
    }
}
