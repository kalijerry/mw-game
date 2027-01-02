//! 精确倾斜水线立方体截断、水密船壳格标注与船体投影足迹多点水面采样。
use crate::body::Water;
use crate::cell::Cell3;
use crate::dense::Dense;
use crate::flood::Hold;
use crate::grid::{mid, Grid};
use crate::hydro::HydroCells;
use crate::skin::point;
use crate::terrain::Ground;
use rapier3d::prelude::{RigidBody, Vector};
use std::collections::HashMap;

/// 退化平面容差（内部 `f64` 计算保证精度）。
const PLANE_EPS: f64 = 1e-4;

/// 实心方块的水动力几何缓存。
#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct HydroCell {
    pub at: Vector,
    pub volume_fraction: f32,
    /// 该水密格是否位于某个敞开/封闭舱室的 26 邻域壳壁上（排开整格外部水体）。
    pub hull_wall: bool,
    /// 关联的舱室索引（若为破损舱壳壁，空隙随进水逐渐失去排开能力）。
    pub wall_hold: u32,
}

/// 构建实心格水动力缓存，标记位于任一非气室水密舱 26 邻域内的船壳壁格。
pub(crate) fn build_hydro_cells(grid: &Grid, holds: &[Hold]) -> HydroCells {
    let Some(dense) = Dense::new(grid) else {
        return HydroCells::default();
    };
    build_hydro_cells_in(grid, &dense, holds)
}

/// 重算船体时复用已经铺开的格子。
pub(crate) fn build_hydro_cells_in(grid: &Grid, dense: &Dense, holds: &[Hold]) -> HydroCells {
    // 邻域要查几十次，按数组查比逐格翻有序表快得多。
    let mut owner = vec![u32::MAX; dense.len()];
    for (idx, h) in holds.iter().enumerate().filter(|(_, h)| !h.gas) {
        for &c in h.raw_cells.iter().filter(|&&c| dense.inside(c)) {
            owner[dense.slot(c)] = idx as u32;
        }
    }
    let near: [isize; 27] = std::array::from_fn(|i| {
        let i = i as i32;
        dense.stride([i / 9 - 1, i / 3 % 3 - 1, i % 3 - 1])
    });
    let mut out = Vec::new();
    for (c, cell) in grid.iter().filter(|(_, cell)| cell.solid) {
        // 实心格在包围盒里，外面还有一圈空格，往任何邻格走都不出数组。
        let own = dense.slot(c);
        let mut near = near.iter().map(|&d| owner[own.wrapping_add_signed(d)]);
        let wall_hold = match cell.watertight {
            true => near.find(|&h| h != u32::MAX).unwrap_or(u32::MAX),
            false => u32::MAX,
        };
        out.push(HydroCell {
            at: point(mid(c)),
            volume_fraction: cell.volume_fraction.clamp(0.0, 1.0),
            hull_wall: wall_hold != u32::MAX,
            wall_hold,
        });
    }
    HydroCells::new(out, holds)
}

/// 沿载具世界投影足迹多点（质心 + 八角点 + 底面四边中点）预检并构建按列查询的局地水场。
pub(crate) fn water_footprint<'a>(
    bounds: Option<(Cell3, Cell3)>,
    body: &RigidBody,
    ground: &'a dyn Ground,
    gravity: Vector,
    reach: f32,
) -> Water<'a> {
    let up = if gravity.length_squared() > 1e-6 {
        -gravity.normalize()
    } else {
        Vector::Y
    };
    let com = body.center_of_mass();
    let ask = reach.ceil() as i32 + 1;
    let mut samples = Vec::with_capacity(13);
    samples.push(com);
    let mut min_y = com.y - reach;
    if let Some((lo, hi)) = bounds {
        let (at, rot) = (body.translation(), *body.rotation());
        let lo_f = Vector::new(lo[0] as f32, lo[1] as f32, lo[2] as f32);
        let hi_f = Vector::new(hi[0] as f32 + 1.0, hi[1] as f32 + 1.0, hi[2] as f32 + 1.0);
        let (mid_x, mid_z) = (0.5 * (lo_f.x + hi_f.x), 0.5 * (lo_f.z + hi_f.z));
        min_y = f32::INFINITY;
        for &lx in &[lo_f.x, hi_f.x] {
            for &ly in &[lo_f.y, hi_f.y] {
                for &lz in &[lo_f.z, hi_f.z] {
                    let wp = at + rot * Vector::new(lx, ly, lz);
                    min_y = min_y.min(wp.y);
                    samples.push(wp);
                }
            }
        }
        for (lx, lz) in [
            (mid_x, lo_f.z),
            (mid_x, hi_f.z),
            (lo_f.x, mid_z),
            (hi_f.x, mid_z),
        ] {
            samples.push(at + rot * Vector::new(lx, lo_f.y, lz));
        }
    }
    let mut max_level: Option<f32> = None;
    let mut cache: HashMap<(i32, i32), (i32, i32, Option<f32>)> = HashMap::new();
    for p in samples {
        if !p.is_finite() {
            continue;
        }
        let cell = [p.x, p.y, p.z].map(|v| v.floor() as i32);
        let col = (cell[0], cell[2]);
        let level = match cache.get(&col) {
            Some(&(lo, hi, level)) if (lo..=hi).contains(&cell[1]) => level,
            _ => {
                let span = ground.water_span(cell, ask);
                cache.insert(col, span);
                span.2
            }
        };
        if let Some(l) = level {
            max_level = Some(max_level.map_or(l, |cur| cur.max(l)));
        }
    }
    let Some(level) = max_level else {
        return Water::dry(up);
    };
    Water::new(up, min_y < level + 1.0, ground, ask, cache)
}

/// 精确计算倾斜单位立方体 `[-0.5, 0.5]³` 被半空间 `p · local_normal <= depth` 截断的浸没体积与局部质心偏移。
pub(crate) fn cell_submerged(depth: f32, local_normal: Vector) -> (f32, Vector) {
    let n = [
        f64::from(local_normal.x),
        f64::from(local_normal.y),
        f64::from(local_normal.z),
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len <= 1e-9 || !depth.is_finite() {
        return (0.0, Vector::ZERO);
    }
    let m = n.map(|v| v / len);
    let signs = m.map(|v| if v >= 0.0 { 1.0 } else { -1.0 });
    let mut axes = [(0usize, m[0].abs()), (1, m[1].abs()), (2, m[2].abs())];
    axes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let [(i0, a), (i1, b), (i2, c)] = axes;
    let s = f64::from(depth) + 0.5 * (a + b + c);
    if s <= 0.0 {
        return (0.0, Vector::ZERO);
    }
    if s >= a + b + c {
        return (1.0, Vector::ZERO);
    }
    let (vol, q0, q1, q2) = if b < PLANE_EPS {
        let f = (s / a).clamp(0.0, 1.0);
        (f, 0.5 * f * f, 0.5 * f, 0.5 * f)
    } else if c < PLANE_EPS {
        clip_2d(s, a, b)
    } else {
        clip_3d(s, a, b, c)
    };
    if vol <= 1e-9 {
        return (0.0, Vector::ZERO);
    }
    let mut local = [0.0f32; 3];
    local[i0] = (signs[i0] * (q0 / vol - 0.5)) as f32;
    local[i1] = (signs[i1] * (q1 / vol - 0.5)) as f32;
    local[i2] = (signs[i2] * (q2 / vol - 0.5)) as f32;
    (
        vol.clamp(0.0, 1.0) as f32,
        Vector::new(local[0], local[1], local[2]),
    )
}

fn clip_2d(s: f64, a: f64, b: f64) -> (f64, f64, f64, f64) {
    let (mut v, mut mx, mut my) = (0.0, 0.0, 0.0);
    for d0 in 0..=1 {
        for d1 in 0..=1 {
            let r = s - a * f64::from(d0) - b * f64::from(d1);
            if r <= 0.0 {
                continue;
            }
            let sgn = if (d0 + d1) % 2 == 0 { 1.0 } else { -1.0 };
            let area = r * r / (2.0 * a * b);
            v += sgn * area;
            mx += sgn * (r * r * r / (6.0 * a * a * b) + f64::from(d0) * area);
            my += sgn * (r * r * r / (6.0 * a * b * b) + f64::from(d1) * area);
        }
    }
    (v, mx, my, 0.5 * v)
}

fn clip_3d(s: f64, a: f64, b: f64, c: f64) -> (f64, f64, f64, f64) {
    let (mut v, mut mx, mut my, mut mz) = (0.0, 0.0, 0.0, 0.0);
    for d0 in 0..=1 {
        for d1 in 0..=1 {
            for d2 in 0..=1 {
                let r = s - a * f64::from(d0) - b * f64::from(d1) - c * f64::from(d2);
                if r <= 0.0 {
                    continue;
                }
                let sgn = if (d0 + d1 + d2) % 2 == 0 { 1.0 } else { -1.0 };
                let r3 = r * r * r;
                let r4 = r3 * r;
                let base = r3 / (6.0 * a * b * c);
                v += sgn * base;
                mx += sgn * (r4 / (24.0 * a * a * b * c) + f64::from(d0) * base);
                my += sgn * (r4 / (24.0 * a * b * b * c) + f64::from(d1) * base);
                mz += sgn * (r4 / (24.0 * a * b * c * c) + f64::from(d2) * base);
            }
        }
    }
    (v, mx, my, mz)
}
