//! 模拟距离范围：玩家水平模拟半径并集与外部强制加载区块集合的合并查询。
//!
//! 本模块只提供纯数据与查询方法，不涉及加载票存储或命令（预留给后续强制加载票接入）。

use crate::ChunkPos;
use mw_coord::{delta, Coord};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// 有效局部模拟范围：`各玩家水平模拟半径之并集 ∪ 外部强制加载区块集合`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimRange {
    centers: Vec<ChunkPos>,
    radius_h: u32,
    forced: BTreeSet<ChunkPos>,
}

impl SimRange {
    /// 以中心区块列表、水平模拟半径（区块）和外部强制加载区块集合构造有效范围。
    pub fn new(centers: Vec<ChunkPos>, radius_h: u32, forced: BTreeSet<ChunkPos>) -> Self {
        Self {
            centers,
            radius_h,
            forced,
        }
    }

    /// 没有任何玩家中心也没有强制加载区块的空范围。
    pub fn empty() -> Self {
        Self::default()
    }

    /// 当前水平模拟半径（区块）。
    pub fn radius_h(&self) -> u32 {
        self.radius_h
    }

    /// 当前在线玩家模拟中心区块列表。
    pub fn centers(&self) -> &[ChunkPos] {
        &self.centers
    }

    /// 当前叠加的外部强制加载区块集合。
    pub fn forced(&self) -> &BTreeSet<ChunkPos> {
        &self.forced
    }

    /// 替换外部强制加载区块集合。
    pub fn set_forced(&mut self, forced: BTreeSet<ChunkPos>) {
        self.forced = forced;
    }

    /// 闭区间区块盒 `[min, max]` 是否与玩家模拟范围并集或外部强制加载区块集合相交。
    pub fn intersects_box(&self, min: ChunkPos, max: ChunkPos) -> bool {
        let min_x = i128::from(min.x);
        let max_x = i128::from(max.x);
        let min_y = i128::from(min.y);
        let max_y = i128::from(max.y);
        let min_z = i128::from(min.z);
        let max_z = i128::from(max.z);
        if self.forced.iter().any(|c| {
            let (cx, cy, cz) = (i128::from(c.x), i128::from(c.y), i128::from(c.z));
            min_x <= cx && cx <= max_x && min_y <= cy && cy <= max_y && min_z <= cz && cz <= max_z
        }) {
            return true;
        }
        let r = i128::from(self.radius_h);
        self.centers.iter().any(|c| {
            let (cx, cz) = (i128::from(c.x), i128::from(c.z));
            cx - r <= max_x && min_x <= cx + r && cz - r <= max_z && min_z <= cz + r
        })
    }

    /// 某区块是否在玩家模拟范围并集或外部强制加载区块集合内。
    pub fn contains(&self, pos: ChunkPos) -> bool {
        self.forced.contains(&pos)
            || self.centers.iter().any(|c| {
                let near = |a, b| delta(a, b).unsigned_abs() <= self.radius_h;
                near(c.x, pos.x) && near(c.z, pos.z)
            })
    }

    /// 某区块坐标数组 `[x, y, z]` 是否在有效模拟范围内。
    pub fn contains_arr(&self, pos: [Coord; 3]) -> bool {
        self.contains(ChunkPos::new(pos[0], pos[1], pos[2]))
    }

    /// 有序集合里落在有效模拟范围内的区块，升序。`span` 取集合里一段坐标，如
    /// `|r| set.range(r).copied()`。只看范围附近的几段，不把整个集合扫一遍；
    /// 结果和逐个用 [`Self::contains`] 筛一样。
    pub fn pick<I: Iterator<Item = ChunkPos>>(
        &self,
        span: impl Fn(RangeInclusive<ChunkPos>) -> I,
    ) -> Vec<ChunkPos> {
        let r = Coord::from(self.radius_h);
        let near = self.centers.iter();
        let mut strips: Vec<_> = near
            .map(|c| (c.x.saturating_sub(r), c.x.saturating_add(r)))
            .chain(self.forced.iter().map(|c| (c.x, c.x)))
            .collect();
        strips.sort_unstable();
        let mut out = Vec::new();
        let mut done: Option<Coord> = None;
        for (from, to) in strips {
            // 几段重叠时只取还没取过的部分。
            let from = done.map_or(from, |d| from.max(d.saturating_add(1)));
            if from > to {
                continue;
            }
            let low = ChunkPos::new(from, Coord::MIN, Coord::MIN);
            let high = ChunkPos::new(to, Coord::MAX, Coord::MAX);
            out.extend(span(low..=high).filter(|&c| self.contains(c)));
            done = Some(to);
        }
        out
    }

    /// 从已加载区块集合中筛出有效模拟区块，并叠加全部强制加载区块。
    pub fn active_chunks(&self, loaded: impl IntoIterator<Item = ChunkPos>) -> BTreeSet<ChunkPos> {
        let mut out = self.forced.clone();
        for c in loaded {
            if self.contains(c) {
                out.insert(c);
            }
        }
        out
    }

    /// 同 [`Self::active_chunks`]，返回 `[Coord; 3]` 集合供物理/掉落域直接使用。
    pub fn active_pos_set(
        &self,
        loaded: impl IntoIterator<Item = ChunkPos>,
    ) -> BTreeSet<[Coord; 3]> {
        self.active_chunks(loaded)
            .into_iter()
            .map(|c| [c.x, c.y, c.z])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_radius_uses_chebyshev_horizontal_distance_and_unions_forced() {
        let range = SimRange::new(
            vec![ChunkPos::new(0, 0, 0), ChunkPos::new(20, 3, 0)],
            4,
            BTreeSet::from([ChunkPos::new(50, -2, -50)]),
        );
        assert!(range.contains(ChunkPos::new(0, 0, 0)));
        assert!(range.contains(ChunkPos::new(4, 9, -4)));
        assert!(!range.contains(ChunkPos::new(5, 0, 0)));
        assert!(range.contains(ChunkPos::new(16, 0, 4)));
        assert!(range.contains(ChunkPos::new(50, -2, -50)));
        assert!(!range.contains(ChunkPos::new(50, 0, -50)));

        let loaded = [
            ChunkPos::new(2, 0, 2),
            ChunkPos::new(10, 0, 0),
            ChunkPos::new(50, -2, -50),
        ];
        let active = range.active_chunks(loaded);
        assert!(active.contains(&ChunkPos::new(2, 0, 2)));
        assert!(!active.contains(&ChunkPos::new(10, 0, 0)));
        assert!(active.contains(&ChunkPos::new(50, -2, -50)));
    }

    #[test]
    fn picking_from_strips_equals_checking_every_chunk() {
        let mut set = BTreeSet::new();
        for x in -12..=12 {
            for y in -1..=1 {
                set.extend((-12..=12).map(|z| ChunkPos::new(x, y, z)));
            }
        }
        let at = ChunkPos::new;
        // 两人范围重叠、分开、没有人，强制加载在范围里外和集合外都有。
        for centers in [
            vec![at(3, 0, 0), at(-1, 5, 6)],
            vec![at(-9, 0, 0), at(9, 0, 2)],
            vec![],
        ] {
            let forced = BTreeSet::from([at(3, 0, 1), at(11, 1, -12), at(50, 0, 0)]);
            for radius in [0, 2, 30] {
                let range = SimRange::new(centers.clone(), radius, forced.clone());
                let all: Vec<_> = set.iter().copied().filter(|&c| range.contains(c)).collect();
                assert_eq!(range.pick(|r| set.range(r).copied()), all);
            }
        }
    }

    #[test]
    fn intersects_box_checks_horizontal_player_radius_and_exact_forced_chunks() {
        let range = SimRange::new(
            vec![ChunkPos::new(0, 0, 0)],
            2,
            BTreeSet::from([ChunkPos::new(20, 3, -10)]),
        );
        // 水平半径忽略 Y；与玩家中心重叠的任意高度盒子都算相交。
        assert!(range.intersects_box(ChunkPos::new(2, 50, 2), ChunkPos::new(4, 60, 4)));
        assert!(!range.intersects_box(ChunkPos::new(3, 0, 0), ChunkPos::new(5, 5, 5)));
        // 强制加载区块精确匹配三维坐标。
        assert!(range.intersects_box(ChunkPos::new(19, 3, -11), ChunkPos::new(20, 4, -10)));
        assert!(!range.intersects_box(ChunkPos::new(19, 4, -11), ChunkPos::new(20, 5, -10)));
        assert!(!SimRange::empty().intersects_box(ChunkPos::new(0, 0, 0), ChunkPos::new(1, 1, 1)));
    }
}
