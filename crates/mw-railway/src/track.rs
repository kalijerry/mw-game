//! 铁轨拓扑：哪些格有轨、怎么相接、闭塞分区怎么划。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::Pos;

/// 一格铁轨。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rail {
    /// 信号机：分区的边界，本身不属于任何分区。
    pub signal: bool,
    /// 会让轨：所在分区可以停车等别的车。
    pub siding: bool,
    /// 架了接触网。信号机处接触网照常通过。
    pub wired: bool,
    /// 铺在道砟上。没有道砟只能慢行。
    pub bedded: bool,
}

/// 四个水平方向：-z、+x、+z、-x。
pub(crate) const WAYS: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

/// `from` 到相邻格 `to` 的方向序号。
pub(crate) fn heading(from: Pos, to: Pos) -> usize {
    let step = [
        mw_coord::delta(to[0], from[0]),
        mw_coord::delta(to[2], from[2]),
    ];
    WAYS.iter().position(|w| *w == step).unwrap_or(0)
}

/// 全部铁轨格。
#[derive(Clone, Debug, Default)]
pub struct Track {
    cells: BTreeMap<Pos, Rail>,
    /// 格到分区号；改过铁轨后清空，用到时重划。
    blocks: BTreeMap<Pos, u32>,
    waiting: BTreeSet<u32>,
    stale: bool,
}

impl Track {
    /// 放一格铁轨；和原来不同时返回 `true`。
    pub fn set(&mut self, at: Pos, rail: Rail) -> bool {
        let changed = self.cells.insert(at, rail) != Some(rail);
        self.stale |= changed;
        changed
    }

    /// 拆一格；本来没有返回 `false`。
    pub fn remove(&mut self, at: Pos) -> bool {
        let changed = self.cells.remove(&at).is_some();
        self.stale |= changed;
        changed
    }

    /// 这一格的铁轨。
    pub fn get(&self, at: Pos) -> Option<Rail> {
        self.cells.get(&at).copied()
    }

    /// 全部铁轨格，按坐标排序。
    pub fn cells(&self) -> impl Iterator<Item = (Pos, Rail)> + '_ {
        self.cells.iter().map(|(&p, &r)| (p, r))
    }

    /// 朝 `way` 相接的下一格：同层优先，其次高一格、低一格。
    pub(crate) fn next(&self, at: Pos, way: usize) -> Option<Pos> {
        let [dx, dz] = WAYS[way % 4];
        [0, 1, -1].into_iter().find_map(|dy| {
            let p = [
                at[0] + i64::from(dx),
                at[1] + i64::from(dy),
                at[2] + i64::from(dz),
            ];
            self.cells.contains_key(&p).then_some(p)
        })
    }

    /// 所在分区号；信号机和没有轨的格为 `None`。
    pub(crate) fn block(&self, at: Pos) -> Option<u32> {
        self.blocks.get(&at).copied()
    }

    /// 这个分区有没有会让轨。
    pub(crate) fn has_siding(&self, block: u32) -> bool {
        self.waiting.contains(&block)
    }

    /// 铁轨变过就重划分区，返回是否重划了。
    pub(crate) fn settle(&mut self) -> bool {
        if !std::mem::take(&mut self.stale) {
            return false;
        }
        self.blocks.clear();
        self.waiting.clear();
        let mut number = 0;
        for (&start, rail) in &self.cells {
            if rail.signal || self.blocks.contains_key(&start) {
                continue;
            }
            let mut queue = VecDeque::from([start]);
            self.blocks.insert(start, number);
            while let Some(cell) = queue.pop_front() {
                if self.cells[&cell].siding {
                    self.waiting.insert(number);
                }
                for way in 0..4 {
                    let Some(n) = self.next(cell, way) else {
                        continue;
                    };
                    if !self.cells[&n].signal && !self.blocks.contains_key(&n) {
                        self.blocks.insert(n, number);
                        queue.push_back(n);
                    }
                }
            }
            number += 1;
        }
        true
    }
}
