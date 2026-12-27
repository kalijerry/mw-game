//! 路网：重载路面和航标连成的格子，从发运场量到就位座的路线。
//!
//! 只认同一高度、前后左右相邻的格子。选路时先少拐弯，再走得短。

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::route::{Leg, Mode};
use crate::Pos;

/// 路面托不住、悬空时的承重，吨。
pub const ROAD_BRIDGE: u32 = 40;
/// 钢桥面悬空时的承重，吨。
pub const DECK_BRIDGE: u32 = 160;

/// 一格路。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub mode: Mode,
    /// 上方连续空着几格；`None` 是量到头都没有遮挡。
    pub clearance: Option<u32>,
    /// 悬空时能承几吨；落在实地上为 `None`。
    pub bridge: Option<u32>,
}

/// 量出来的一条路线：逐格的路段和对应的位置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub mode: Mode,
    pub cells: Vec<Pos>,
    pub legs: Vec<Leg>,
}

const STEPS: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

fn step(p: Pos, dir: usize, n: i64) -> Pos {
    let (x, z) = STEPS[dir];
    [p[0].saturating_add(x * n), p[1], p[2].saturating_add(z * n)]
}

/// `a` 和 `b` 水平相邻且高差不超过一格。
pub(crate) fn beside(a: Pos, b: Pos) -> bool {
    a[0].abs_diff(b[0]) + a[2].abs_diff(b[2]) == 1 && a[1].abs_diff(b[1]) <= 1
}

/// 全部路格。
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub(crate) cells: BTreeMap<Pos, Cell>,
}

/// 路宽最多数到这么多格。
const MAX_WIDTH: i64 = 9;
/// 一次最多探这么多格。
const MAX_SEARCH: usize = 20_000;

impl Grid {
    pub fn set(&mut self, at: Pos, cell: Option<Cell>) {
        match cell {
            Some(cell) => self.cells.insert(at, cell),
            None => self.cells.remove(&at),
        };
    }

    pub fn get(&self, at: Pos) -> Option<Cell> {
        self.cells.get(&at).copied()
    }

    /// 垂直于行进方向的连续路宽。
    fn width(&self, at: Pos, dir: usize, mode: Mode) -> u32 {
        let mut n = 1;
        for side in [(dir + 1) % 4, (dir + 3) % 4] {
            for i in 1..MAX_WIDTH {
                if self.get(step(at, side, i)).map(|c| c.mode) != Some(mode) {
                    break;
                }
                n += 1;
            }
        }
        n.min(MAX_WIDTH as u32)
    }

    /// 从挨着 `from` 的路格走到挨着 `to` 的路格，`mode` 一种路走到底。
    pub fn route(&self, from: Pos, to: Pos, mode: Mode) -> Option<Route> {
        type State = (Pos, usize);
        let mut best: BTreeMap<State, ((u32, u32), Option<State>)> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        for (&at, cell) in &self.cells {
            if cell.mode == mode && beside(at, from) {
                for dir in 0..4 {
                    best.insert((at, dir), ((0, 0), None));
                    open.push(Reverse(((0u32, 0u32), at, dir)));
                }
            }
        }
        while let Some(Reverse((cost, at, dir))) = open.pop() {
            if best.get(&(at, dir)).is_some_and(|b| b.0 < cost) {
                continue;
            }
            if beside(at, to) {
                let mut path = vec![at];
                let mut now = (at, dir);
                while let Some(prev) = best.get(&now).and_then(|b| b.1) {
                    path.push(prev.0);
                    now = prev;
                }
                path.reverse();
                return Some(self.measure(path, mode));
            }
            if best.len() > MAX_SEARCH {
                return None;
            }
            for next_dir in [dir, (dir + 1) % 4, (dir + 3) % 4] {
                let next = step(at, next_dir, 1);
                if self.get(next).map(|c| c.mode) != Some(mode) {
                    continue;
                }
                // 刚出发时朝哪边都不算拐弯。
                let started = best.get(&(at, dir)).is_some_and(|b| b.1.is_some());
                let turn = u32::from(started && next_dir != dir);
                let cost = (cost.0 + turn, cost.1 + 1);
                if best.get(&(next, next_dir)).is_none_or(|b| cost < b.0) {
                    best.insert((next, next_dir), (cost, Some((at, dir))));
                    open.push(Reverse((cost, next, next_dir)));
                }
            }
        }
        None
    }

    /// 弯道半径取拐点前后两段直路里短的那段（格）。
    fn measure(&self, cells: Vec<Pos>, mode: Mode) -> Route {
        let dir_of = |a: Pos, b: Pos| (0..4).find(|&d| step(a, d, 1) == b).unwrap_or(0);
        let dirs: Vec<usize> = cells.windows(2).map(|w| dir_of(w[0], w[1])).collect();
        let mut bends = vec![None; cells.len()];
        for i in 1..dirs.len() {
            if dirs[i] != dirs[i - 1] {
                let before = dirs[..i].iter().rev().take_while(|&&d| d == dirs[i - 1]);
                let after = dirs[i..].iter().take_while(|&&d| d == dirs[i]);
                bends[i] = Some(before.count().min(after.count()) as u32);
            }
        }
        let legs = cells.iter().enumerate().map(|(i, &at)| {
            let cell = self.cells[&at];
            let dir = dirs.get(i).or_else(|| dirs.last()).copied().unwrap_or(0);
            let mut width = self.width(at, dir, mode);
            // 拐点上横向的路是另一段路本身，按来向再量一次取小。
            if bends[i].is_some() {
                width = width.min(self.width(at, dirs[i - 1], mode));
            }
            Leg {
                mode,
                length: 1,
                width: Some(width),
                clearance: cell.clearance,
                bend: bends[i],
                bridge: cell.bridge,
            }
        });
        let legs = legs.collect();
        Route { mode, cells, legs }
    }
}
