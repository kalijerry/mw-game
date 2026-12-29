//! 方块格内碰撞盒子及掉落物贴面探测、分轴连续扫掠计算。
//!
//! 盒子坐标相对所在格最小角、单位为格（`1/32` 格可被 `f32` 精确表示）。
//! 栅栏等超出格顶的方块最高伸出半格，因此采样格子时向下多看半格。

use crate::physics::{Field, FACE_EPS, RADIUS};
use mw_coord::Coord;

/// 格内阻挡掉落物的轴对齐盒子，坐标为相对该格最小角的局部小数（单位为格）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellBox {
    /// 最小角（相对格原点，格）。
    pub min: [f32; 3],
    /// 最大角（相对格原点，格）。
    pub max: [f32; 3],
}

impl CellBox {
    /// 整格盒子 `[0, 1]^3`。
    pub const FULL: Self = Self {
        min: [0.0; 3],
        max: [1.0; 3],
    };

    /// 由局部最小角与最大角构造盒子。
    pub const fn new(min: [f32; 3], max: [f32; 3]) -> Self {
        Self { min, max }
    }
}

/// 位置是双精度，两个尺寸也按双精度参与计算。
const R: f64 = RADIUS as f64;
const EPS: f64 = FACE_EPS as f64;

/// 栅栏与关着的栅栏门向上超出格顶半格，采样候选格时向下多看这段距离。
const BARRIER_REACH: f64 = 0.5;

/// 遍历 `cell` 内所有阻挡掉落物的世界坐标盒子 `(min, max)`。
fn for_each_world_box(
    field: &dyn Field,
    cell: [Coord; 3],
    mut visit: impl FnMut([f64; 3], [f64; 3]) -> bool,
) -> bool {
    let base = [cell[0] as f64, cell[1] as f64, cell[2] as f64];
    let corner = |v: [f32; 3]| [0, 1, 2].map(|i| base[i] + f64::from(v[i]));
    match field.boxes(cell) {
        None => {
            if field.solid(cell) {
                let max = [base[0] + 1.0, base[1] + 1.0, base[2] + 1.0];
                return visit(base, max);
            }
            false
        }
        Some(list) => {
            for b in list {
                let min = corner(b.min);
                let max = corner(b.max);
                if visit(min, max) {
                    return true;
                }
            }
            false
        }
    }
}

fn overlaps_closed(a_min: [f64; 3], a_max: [f64; 3], b_min: [f64; 3], b_max: [f64; 3]) -> bool {
    a_min[0] <= b_max[0]
        && a_max[0] >= b_min[0]
        && a_min[1] <= b_max[1]
        && a_max[1] >= b_min[1]
        && a_min[2] <= b_max[2]
        && a_max[2] >= b_min[2]
}

fn cell_range(lo: f64, hi: f64) -> (Coord, Coord) {
    (lo.floor() as Coord, hi.floor() as Coord)
}

/// 返回与探测盒 `[p_min, p_max]` 相交的首个阻挡格坐标。
pub(crate) fn probe_hit(field: &dyn Field, p_min: [f64; 3], p_max: [f64; 3]) -> Option<[Coord; 3]> {
    let (x0, x1) = cell_range(p_min[0], p_max[0]);
    let (y0, y1) = cell_range(p_min[1] - BARRIER_REACH, p_max[1]);
    let (z0, z1) = cell_range(p_min[2], p_max[2]);
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let cell = [x, y, z];
                let hit = for_each_world_box(field, cell, |s_min, s_max| {
                    overlaps_closed(p_min, p_max, s_min, s_max)
                });
                if hit {
                    return Some(cell);
                }
            }
        }
    }
    None
}

/// 单轴连续扫掠命中的停下位置、命中格坐标与单位接触法线。
pub(crate) struct SweepHit {
    /// 停下时的掉落物中心坐标（沿扫掠轴）。
    pub(crate) stop: f64,
    /// 命中阻挡盒所属的世界整数格坐标。
    pub(crate) cell: [Coord; 3],
    /// 指向掉落物受力侧的单位法线。
    pub(crate) normal: [f64; 3],
}

/// 沿 `axis` 连续扫掠位移 `delta`；若命中阻挡面，返回停下坐标、命中格与接触法线。
pub(crate) fn sweep_axis(
    field: &dyn Field,
    pos: [f64; 3],
    axis: usize,
    delta: f64,
) -> Option<SweepHit> {
    let b_min = [pos[0] - R, pos[1] - R, pos[2] - R];
    let b_max = [pos[0] + R, pos[1] + R, pos[2] + R];
    let mut lo = b_min;
    let mut hi = b_max;
    if delta > 0.0 {
        hi[axis] += delta + EPS;
    } else {
        lo[axis] += delta - EPS;
    }
    let (x0, x1) = cell_range(lo[0], hi[0]);
    let (y0, y1) = cell_range(lo[1] - BARRIER_REACH, hi[1]);
    let (z0, z1) = cell_range(lo[2], hi[2]);
    let a1 = (axis + 1) % 3;
    let a2 = (axis + 2) % 3;

    let mut best_gap: Option<f64> = None;
    let mut best_hit: Option<SweepHit> = None;
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let cell = [x, y, z];
                for_each_world_box(field, cell, |s_min, s_max| {
                    let cross = b_min[a1] < s_max[a1] - EPS
                        && b_max[a1] > s_min[a1] + EPS
                        && b_min[a2] < s_max[a2] - EPS
                        && b_max[a2] > s_min[a2] + EPS;
                    if !cross {
                        return false;
                    }
                    if delta > 0.0 {
                        let gap = s_min[axis] - b_max[axis];
                        if gap >= -EPS && gap <= delta && best_gap.is_none_or(|prev| gap < prev) {
                            let mut normal = [0.0; 3];
                            normal[axis] = -1.0;
                            best_gap = Some(gap);
                            best_hit = Some(SweepHit {
                                stop: s_min[axis] - R - EPS,
                                cell,
                                normal,
                            });
                        }
                    } else {
                        let gap = s_max[axis] - b_min[axis];
                        if gap <= EPS && gap >= delta && best_gap.is_none_or(|prev| gap > prev) {
                            let mut normal = [0.0; 3];
                            normal[axis] = 1.0;
                            best_gap = Some(gap);
                            best_hit = Some(SweepHit {
                                stop: s_max[axis] + R,
                                cell,
                                normal,
                            });
                        }
                    }
                    false
                });
            }
        }
    }
    best_hit
}
