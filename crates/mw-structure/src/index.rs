//! 控制器的空间索引：每个区块记着哪些结构可能占到它。
//!
//! 登记时按四个朝向各自的范围盒，把控制器写进碰到的每个区块，因此“某格变了”和“某区块到了”
//! 都只需查一个桶，代价只和附近的控制器数量有关。长条结构的四个盒子合起来是十字形，
//! 不按最长的一边取整个立方体，否则一座六十四节的结构要占上千个区块。

use crate::blueprint::{Blueprint, Bounds, Facing};
use mw_world::{coord, delta, BlockPos, ChunkPos, Coord, CHUNK_SIZE};
use std::collections::{BTreeSet, HashMap};

/// 桶里的一项：控制器位置与它的蓝图编号。
type Entry = (BlockPos, usize);

/// 区块到控制器的反向索引。只按键查询，从不遍历整张表，散列顺序不会影响结果。
#[derive(Default)]
pub(crate) struct ReachIndex {
    /// 每份蓝图四个朝向的范围盒，按蓝图编号排；延迟蓝图首次追踪到控制器时填入。
    shapes: Vec<Option<[Bounds; 4]>>,
    /// 每份蓝图的检查半径，与其中最大的一个。
    reaches: Vec<Option<i32>>,
    widest: i32,
    buckets: HashMap<ChunkPos, Vec<Entry>>,
}

/// 从 `a + min` 到 `a + max` 跨过的区块坐标。
fn span(a: Coord, min: i32, max: i32) -> std::ops::RangeInclusive<Coord> {
    let chunk = |v: Coord| v.div_euclid(coord(CHUNK_SIZE));
    chunk(a.saturating_add(coord(min)))..=chunk(a.saturating_add(coord(max)))
}

/// 一根轴上隔几格，太远时封顶。
fn gap(a: Coord, b: Coord) -> u32 {
    delta(a, b).unsigned_abs()
}

fn inside(b: &Bounds, c: BlockPos, pos: BlockPos) -> bool {
    let on = |axis: usize, c: Coord, p: Coord| {
        let d = p - c;
        (i64::from(b.min[axis])..=i64::from(b.max[axis])).contains(&d)
    };
    on(0, c.x, pos.x) && on(1, c.y, pos.y) && on(2, c.z, pos.z)
}

impl ReachIndex {
    /// 登记下一份蓝图的范围，编号与跟踪器里的蓝图编号相同。
    pub(crate) fn add_shape(&mut self, bp: &Blueprint) {
        self.shapes.push(Some(Facing::ALL.map(|f| bp.bounds(f))));
        self.reaches.push(Some(bp.reach()));
        self.widest = self.widest.max(bp.reach());
    }

    /// 为延迟展开的蓝图预留槽位；首次追踪到控制器前不会出现在任何桶里。
    pub(crate) fn add_deferred(&mut self) {
        self.shapes.push(None);
        self.reaches.push(None);
    }

    /// 在首次把某张蓝图的控制器放进索引前补齐其范围盒与检查半径。
    pub(crate) fn ensure_shape(&mut self, index: usize, bp: &Blueprint) {
        if self.shapes[index].is_none() {
            let reach = bp.reach();
            self.shapes[index] = Some(Facing::ALL.map(|f| bp.bounds(f)));
            self.reaches[index] = Some(reach);
            self.widest = self.widest.max(reach);
        }
    }

    /// `(c, blueprint)` 碰到的全部区块，不重复。
    fn touched(&self, (c, blueprint): Entry) -> BTreeSet<ChunkPos> {
        let mut out = BTreeSet::new();
        let Some(shapes) = self.shapes[blueprint].as_ref() else {
            return out;
        };
        for b in shapes {
            for x in span(c.x, b.min[0], b.max[0]) {
                for y in span(c.y, b.min[1], b.max[1]) {
                    out.extend(span(c.z, b.min[2], b.max[2]).map(|z| ChunkPos::new(x, y, z)));
                }
            }
        }
        out
    }

    /// 登记一个控制器。同一位置不得重复登记。
    pub(crate) fn insert(&mut self, entry: Entry) {
        for chunk in self.touched(entry) {
            self.buckets.entry(chunk).or_default().push(entry);
        }
    }

    /// 撤掉一个控制器，蓝图编号与登记时相同。空桶一并删除。
    pub(crate) fn remove(&mut self, entry: Entry) {
        for chunk in self.touched(entry) {
            let Some(bucket) = self.buckets.get_mut(&chunk) else {
                continue;
            };
            if let Some(i) = bucket.iter().position(|e| *e == entry) {
                bucket.swap_remove(i);
            }
            if bucket.is_empty() {
                self.buckets.remove(&chunk);
            }
        }
    }

    /// 可能占到 `pos` 这一格的控制器，顺序不定。
    pub(crate) fn reaching(&self, pos: BlockPos) -> impl Iterator<Item = BlockPos> + '_ {
        let bucket = self.buckets.get(&pos.chunk()).into_iter().flatten();
        bucket
            .filter(move |&&(c, bp)| {
                self.shapes[bp]
                    .as_ref()
                    .is_some_and(|shapes| shapes.iter().any(|b| inside(b, c, pos)))
            })
            .map(|&(c, _)| c)
    }

    /// 有格子落在 `away` 这些区块里、且检查半径盖得住 `pos` 的控制器，可能重复。
    ///
    /// 平时一次编辑只惊动盒子盖住它的结构。结构缺了区块时，上次结果已经和世界对不上，
    /// 附近任何编辑都要让它重查，下游设备才会按散架停放存量，而不是照残缺的结构重算。
    pub(crate) fn missing_near<'a>(
        &'a self,
        away: &'a BTreeSet<ChunkPos>,
        pos: BlockPos,
    ) -> impl Iterator<Item = BlockPos> + 'a {
        let near = pos.chunk();
        // 控制器离编辑、缺的区块离控制器都不超过最大半径。
        let far = (self.widest / CHUNK_SIZE + 1) * 2;
        let from = ChunkPos::new(near.x - coord(far), Coord::MIN, Coord::MIN);
        let to = ChunkPos::new(near.x + coord(far), Coord::MAX, Coord::MAX);
        away.range(from..=to)
            .filter(move |c| gap(near.y, c.y).max(gap(near.z, c.z)) <= far as u32)
            .filter_map(|c| self.buckets.get(c))
            .flatten()
            .filter(move |&&(c, bp)| {
                let Some(r) = self.reaches[bp] else {
                    return false;
                };
                let r = r as u32;
                let d = [gap(c.x, pos.x), gap(c.y, pos.y), gap(c.z, pos.z)];
                d.iter().all(|&d| d <= r)
            })
            .map(|&(c, _)| c)
    }

    /// 可能占到 `chunk` 的控制器，顺序不定。
    pub(crate) fn touching(&self, chunk: ChunkPos) -> impl Iterator<Item = BlockPos> + '_ {
        let bucket = self.buckets.get(&chunk).into_iter().flatten();
        bucket.map(|&(c, _)| c)
    }

    /// 有没有结构可能占到 `chunk`。
    pub(crate) fn touches(&self, chunk: ChunkPos) -> bool {
        self.buckets.contains_key(&chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, Slot, Telescope};

    #[test]
    fn removing_a_controller_leaves_nothing_behind() {
        let cell = |at| Cell {
            at,
            slot: Slot::Shell {
                allowed: vec![],
                optional: false,
            },
        };
        let mut index = ReachIndex::default();
        index.add_shape(&Blueprint {
            id: "long".into(),
            controllers: vec![],
            cells: vec![cell([0, 20, 0])],
            telescope: Some(Telescope {
                step: [1, 0, 0],
                cells: vec![cell([1, 0, 0])],
                tail: vec![cell([1, 0, 0])],
                min: 1,
                max: 64,
            }),
        });
        let all = [(0, 0, 0), (-1, 3, 40), (5, 0, 0)].map(|(x, y, z)| BlockPos::new(x, y, z));
        all.iter().for_each(|&c| index.insert((c, 0)));
        assert!(index.buckets.len() > 8);
        for (gone, &c) in all.iter().enumerate() {
            index.remove((c, 0));
            let left = index.buckets.values().flatten();
            assert!(left.clone().all(|e| all[gone + 1..].contains(&e.0)));
        }
        assert!(index.buckets.is_empty());
    }
}
