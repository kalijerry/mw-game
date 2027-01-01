//! 船舱和气室：哪些空格水灌不进来，以及所有可能漫水进水的边沿开口。
//!
//! 对包围盒外一圈做“最低边沿”搜索：每个空格求出从外面走到它，路上最高点最低能是多少。
//! 边沿高于自己的连通空格集合为一个独立水密舱室；怎么走都进不来的是密闭室。
//! 仅 [`crate::Cell::watertight`] 为真的实心格挡水（翼面、舵面等非水密件不参与封水）。
use crate::cell::{Cell3, DIRS};
use crate::dense::Dense;
use crate::drive::ballast::Ballast;
use crate::flood::Hold;
use crate::grid::{step, Grid};
use crate::skin::center;
use crate::{CraftId, Part, World};
use rapier3d::prelude::Vector;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// 舱口只接通舷外和一个水舱，隔舱门不能从外界引水。
pub(crate) struct Hatch {
    pub cell: Cell3,
    pub hold: usize,
    pub port: Vector,
}

impl Hatch {
    pub(crate) fn locate(grid: &Grid, holds: &[Hold], cell: Cell3) -> Option<Self> {
        if grid.get(cell)?.part != Part::Hatch {
            return None;
        }
        let room = |at| {
            holds
                .iter()
                .position(|h| h.raw_cells.binary_search(&at).is_ok())
        };
        for d in DIRS {
            let inside = step(cell, d);
            let outside = step(cell, d.map(|v| -v));
            let Some(hold) = room(inside) else { continue };
            if !holds[hold].gas
                && room(outside).is_none()
                && !grid.get(outside).is_some_and(|c| c.solid && c.watertight)
            {
                return Some(Self {
                    cell,
                    hold,
                    port: (center(cell) + center(outside)) * 0.5,
                });
            }
        }
        None
    }
}

impl Ballast {
    pub fn refresh_hatches(&mut self, grid: &Grid, holds: &[Hold]) {
        self.hold_count = holds.len();
        self.hatches.retain_mut(|h| {
            let Some(now) = Hatch::locate(grid, holds, h.cell) else {
                return false;
            };
            *h = now;
            true
        });
        self.hatches.sort_unstable_by_key(|h| (h.hold, h.cell));
    }
}

impl World {
    /// 在不拆除舱壁的情况下开闭外舱口。无此载具、不是外舱口或未通向水舱时返回假。
    pub fn set_hatch(&mut self, id: CraftId, cell: Cell3, open: bool) -> bool {
        let Some(c) = self.crafts.get_mut(&id) else {
            return false;
        };
        let Some(hatch) = Hatch::locate(&c.grid, &c.holds, cell) else {
            return false;
        };
        if c.ballast.hold_count != c.holds.len() {
            c.ballast.refresh_hatches(&c.grid, &c.holds);
        }
        let list = &mut c.ballast.hatches;
        match list.binary_search_by_key(&(hatch.hold, cell), |h| (h.hold, h.cell)) {
            Ok(i) if !open => {
                list.remove(i);
            }
            Err(i) if open => list.insert(i, hatch),
            _ => return true,
        }
        self.bodies[c.body].wake_up(true);
        true
    }
}

/// 一个独立水密舱室（开口敞舱或封闭气室）。
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// 最低进水边沿代表格（供兼容与排序）；密闭室为 `None`。
    pub lip: Option<Cell3>,
    /// 该舱室全部敞开边沿格（去重排序）。倾斜时任一侧没入局地水线即触发进水。
    pub rims: Vec<Cell3>,
    /// 舱室里的空格。
    pub cells: Vec<Cell3>,
    /// 外皮多半是气囊布的密闭室，加热后有升力。
    pub gas: bool,
}

/// 找出所有舱室。用时和内存与包围盒的体积成正比。
#[must_use]
pub fn rooms(grid: &Grid) -> Vec<Room> {
    Dense::new(grid).map_or_else(Vec::new, |d| rooms_in(&d))
}

/// 挡水的格子（实心且水密）。
const WALL: u32 = u32::MAX - 1;
/// 从外面走不到的格子。
const NEW: u32 = u32::MAX;

/// 同 [`rooms`]，格子已经铺开。
pub(crate) fn rooms_in(dense: &Dense) -> Vec<Room> {
    let wall = |i| if dense.watertight(i) { WALL } else { NEW };
    let mut lip: Vec<u32> = (0..dense.len()).map(wall).collect();
    // 外圈都连通，从最低的一角开始即可。
    // 水位只升不降，按高度分桶和整个排一个堆的次序一样，堆小得多。
    let mut heaps: Vec<BinaryHeap<Reverse<usize>>> = vec![BinaryHeap::new(); dense.height()];
    lip[0] = 0;
    heaps[0].push(Reverse(0usize));
    let mut low = 0;
    while low < heaps.len() {
        let Some(Reverse(i)) = heaps[low].pop() else {
            low += 1;
            continue;
        };
        for j in dense.neighbors(i) {
            if j == dense.len() || lip[j] != NEW {
                continue;
            }
            let layer = dense.layer(j);
            lip[j] = if layer >= low { j as u32 } else { lip[i] };
            heaps[low.max(layer)].push(Reverse(j));
        }
    }
    collect(dense, &lip)
}

fn is_protected_open(dense: &Dense, lip: &[u32], i: usize) -> bool {
    let l = lip[i];
    if l == WALL || l == NEW || l as usize == i {
        return false;
    }
    dense.layer(l as usize) > dense.layer(i)
}

fn collect(dense: &Dense, lip: &[u32]) -> Vec<Room> {
    let mut out: Vec<Room> = Vec::new();
    let mut seen = vec![false; lip.len()];
    let strides = dense.strides();
    for i in 0..lip.len() {
        if lip[i] == WALL || seen[i] {
            continue;
        }
        if lip[i] != NEW {
            if !is_protected_open(dense, lip, i) {
                continue;
            }
            // 按连通分量合并同一个敞开舱室，避免隔舱被误合并、也避免同一舱室只记一个边沿。
            let (cells, rims, min_lip) = gather_open_hold(dense, lip, &mut seen, i);
            out.push(Room {
                lip: min_lip,
                rims,
                cells,
                gas: false,
            });
            continue;
        }
        let (mut cells, mut cloth, mut skin) = (Vec::new(), 0usize, 0usize);
        let mut todo = vec![i];
        seen[i] = true;
        while let Some(k) = todo.pop() {
            cells.push(k);
            // 密闭室不会挨着数组的边，走一步总在里面。
            for j in strides.map(|d| k.wrapping_add_signed(d)) {
                if lip[j] == NEW && !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                } else if lip[j] == WALL {
                    skin += 1;
                    cloth += usize::from(dense.cloth(j));
                }
            }
        }
        cells.sort_unstable();
        out.push(Room {
            lip: None,
            rims: Vec::new(),
            cells: cells.into_iter().map(|k| dense.at(k)).collect(),
            gas: cloth * 2 > skin,
        });
    }
    out
}

fn gather_open_hold(
    dense: &Dense,
    lip: &[u32],
    seen: &mut [bool],
    start: usize,
) -> (Vec<Cell3>, Vec<Cell3>, Option<Cell3>) {
    let mut cells = Vec::new();
    let mut rim_set = BTreeSet::new();
    let mut todo = vec![start];
    let mut best_lip: Option<usize> = None;
    seen[start] = true;
    while let Some(k) = todo.pop() {
        cells.push(k);
        let edge = lip[k] as usize;
        if best_lip.is_none_or(|b| (dense.layer(edge), edge) < (dense.layer(b), b)) {
            best_lip = Some(edge);
        }
        for (d, j) in DIRS.into_iter().zip(dense.neighbors(k)) {
            if j == dense.len() {
                rim_set.insert(step(dense.at(k), d));
                continue;
            }
            if lip[j] == WALL {
                continue;
            }
            if is_protected_open(dense, lip, j) {
                if !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                }
            } else {
                // 非水密壁或高于最低边沿的敞口均视为该舱室的边沿开口。
                rim_set.insert(dense.at(j));
            }
        }
    }
    cells.sort_unstable();
    let rims: Vec<Cell3> = rim_set.into_iter().collect();
    let lip = best_lip
        .map(|i| dense.at(i))
        .or_else(|| rims.iter().copied().min_by_key(|c| (c[1], *c)));
    (cells.into_iter().map(|i| dense.at(i)).collect(), rims, lip)
}
