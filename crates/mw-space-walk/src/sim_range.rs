//! 附着空间（载具包围盒与大环）与模拟距离范围的相交判定，供单机与服务端共用。

use mw_motion::Pose;
use mw_ring::RingShape;
use mw_space::{Grid, Placed};
use mw_world::sim_range::SimRange;
use mw_world::{ChunkPos, Coord, CHUNK_SIZE};

const BOUND_EPS: f64 = 1e-6;

/// 把双精度世界坐标换算成所在区块坐标；超出当前坐标表示范围或非有限值时返回 `None`。
fn chunk_of_coord(v: f64) -> Option<Coord> {
    if !v.is_finite() {
        return None;
    }
    let f = v.floor();
    if f < i64::MIN as f64 || f >= i64::MAX as f64 {
        return None;
    }
    let block = mw_world::from_i64(f as i64)?;
    Some(block.div_euclid(mw_world::coord(CHUNK_SIZE)))
}

/// 把外层世界连续包围盒换算成闭区间区块盒 `[min, max]`；上界向内收缩微量以避免贴边误伤邻块。
fn outer_aabb_chunks(min: [f64; 3], max: [f64; 3]) -> Option<(ChunkPos, ChunkPos)> {
    let hi_adj = std::array::from_fn::<_, 3, _>(|i| (max[i] - BOUND_EPS).max(min[i]));
    let lo_c = [
        chunk_of_coord(min[0])?,
        chunk_of_coord(min[1])?,
        chunk_of_coord(min[2])?,
    ];
    let hi_c = [
        chunk_of_coord(hi_adj[0])?,
        chunk_of_coord(hi_adj[1])?,
        chunk_of_coord(hi_adj[2])?,
    ];
    Some((
        ChunkPos::new(lo_c[0], lo_c[1], lo_c[2]),
        ChunkPos::new(hi_c[0], hi_c[1], hi_c[2]),
    ))
}

/// 将局部包围盒的 8 个顶点经 `pose` 变换到外层世界，返回外层 AABB。
fn transformed_aabb(pose: Pose, lo: [f64; 3], hi: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for x in [lo[0], hi[0]] {
        for y in [lo[1], hi[1]] {
            for z in [lo[2], hi[2]] {
                let p = pose.point_out([x, y, z]);
                if !p.iter().all(|v| v.is_finite()) {
                    return None;
                }
                for i in 0..3 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
        }
    }
    Some((min, max))
}

/// 判断局部整格包围盒 `[lo, hi]`（两端包含）经 `pose` 摆放后是否与模拟范围相交。
#[must_use]
pub fn box_intersects_sim_range(pose: Pose, lo: [i32; 3], hi: [i32; 3], range: &SimRange) -> bool {
    let lo_f = lo.map(f64::from);
    let hi_f = hi.map(|v| f64::from(v) + 1.0);
    let Some((min, max)) = transformed_aabb(pose, lo_f, hi_f) else {
        return false;
    };
    let Some((cmin, cmax)) = outer_aabb_chunks(min, max) else {
        return false;
    };
    range.intersects_box(cmin, cmax)
}

/// 判断点 `(px, pz)` 到水平矩形 `[x0, x1] × [z0, z1]` 的欧氏距离是否不超过 `margin`。
fn point_near_rect_xz(
    px: f64,
    pz: f64,
    (x0, x1): (f64, f64),
    (z0, z1): (f64, f64),
    margin: f64,
) -> bool {
    let dx = if px < x0 {
        x0 - px
    } else if px > x1 {
        px - x1
    } else {
        0.0
    };
    let dz = if pz < z0 {
        z0 - pz
    } else if pz > z1 {
        pz - z1
    } else {
        0.0
    };
    dx * dx + dz * dz <= margin * margin
}

/// 判断大环在给定姿态下是否与模拟范围（玩家水平范围并集 ∪ 强制加载区块）相交。
///
/// - 强制加载区块按区块中心到环面的有符号距离判定，避免大环中空区域被误判为活跃。
/// - 玩家水平模拟范围按沿环采样点到玩家水平矩形的距离判定，对任意倾角均保守无漏检。
#[must_use]
pub fn ring_intersects_sim_range(pose: Pose, shape: RingShape, range: &SimRange) -> bool {
    let r_out = shape.radius() + shape.rim();
    let half_w = shape.deck_width() / 2.0 + shape.rim();
    let Some((min, max)) =
        transformed_aabb(pose, [-r_out, -r_out, -half_w], [r_out, r_out, half_w])
    else {
        return false;
    };
    let Some((cmin, cmax)) = outer_aabb_chunks(min, max) else {
        return false;
    };
    if !range.intersects_box(cmin, cmax) {
        return false;
    }

    let cs = f64::from(CHUNK_SIZE);
    let chunk_half_diag = 0.5 * cs * 3.0_f64.sqrt();
    for fc in range.forced() {
        if fc.x < cmin.x
            || fc.x > cmax.x
            || fc.y < cmin.y
            || fc.y > cmax.y
            || fc.z < cmin.z
            || fc.z > cmax.z
        {
            continue;
        }
        let center = [
            (fc.x as f64 + 0.5) * cs,
            (fc.y as f64 + 0.5) * cs,
            (fc.z as f64 + 0.5) * cs,
        ];
        let flat = shape.to_flat(pose.point_in(center));
        if flat.h.is_finite() && flat.h <= chunk_half_diag {
            return true;
        }
    }

    if range.centers().is_empty() {
        return false;
    }
    let r_major = shape.radius();
    let samples = ((f64::from(shape.along())) / cs).ceil().clamp(32.0, 512.0) as usize;
    let cross_r = shape.rim().hypot(half_w);
    let arc_gap = std::f64::consts::PI * r_major / (samples as f64);
    let margin = cross_r + arc_gap;
    let radius_blocks = f64::from(range.radius_h());
    let rects: Vec<((f64, f64), (f64, f64))> = range
        .centers()
        .iter()
        .map(|c| {
            let x0 = (c.x as f64 - radius_blocks) * cs;
            let x1 = (c.x as f64 + radius_blocks + 1.0) * cs;
            let z0 = (c.z as f64 - radius_blocks) * cs;
            let z1 = (c.z as f64 + radius_blocks + 1.0) * cs;
            ((x0, x1), (z0, z1))
        })
        .collect();
    for i in 0..samples {
        let angle = (i as f64) * std::f64::consts::TAU / (samples as f64);
        let (sin, cos) = angle.sin_cos();
        let p = pose.point_out([r_major * sin, -r_major * cos, 0.0]);
        if !p.iter().all(|v| v.is_finite()) {
            continue;
        }
        if rects
            .iter()
            .any(|&(xr, zr)| point_near_rect_xz(p[0], p[2], xr, zr, margin))
        {
            return true;
        }
    }
    false
}

/// 判断已摆放的附着空间（大环或载具）是否与模拟范围相交。
///
/// 直线载具缺失局部包围盒时，退化为检测姿态原点 `pose.at` 所在区块。
#[must_use]
pub fn placed_intersects_sim_range(
    placed: Placed,
    local_bounds: Option<([i32; 3], [i32; 3])>,
    range: &SimRange,
) -> bool {
    match placed.grid {
        Grid::Ring(shape) => ring_intersects_sim_range(placed.pose, shape, range),
        Grid::Straight => match local_bounds {
            Some((lo, hi)) => box_intersects_sim_range(placed.pose, lo, hi, range),
            None => {
                let (Some(cx), Some(cy), Some(cz)) = (
                    chunk_of_coord(placed.pose.at[0]),
                    chunk_of_coord(placed.pose.at[1]),
                    chunk_of_coord(placed.pose.at[2]),
                ) else {
                    return false;
                };
                range.contains(ChunkPos::new(cx, cy, cz))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_motion::Quat;
    use std::collections::BTreeSet;

    fn pose_at(at: [f64; 3], turn: Quat) -> Pose {
        Pose {
            at,
            turn,
            velocity: [0.0; 3],
            spin: [0.0; 3],
        }
    }

    #[test]
    fn box_intersection_handles_range_boundaries_rotation_and_forced_chunks() {
        let range = SimRange::new(vec![ChunkPos::new(0, 0, 0)], 1, BTreeSet::new());
        let near = pose_at([0.0, 100.0, 0.0], Quat::IDENTITY);
        assert!(box_intersects_sim_range(near, [0, 0, 0], [3, 2, 3], &range));
        let far = pose_at([200.0, 0.0, 0.0], Quat::IDENTITY);
        assert!(!box_intersects_sim_range(far, [0, 0, 0], [3, 2, 3], &range));

        // 贴在区块 [0, 16) 上界时不误触区块 1。
        let forced_c1 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(1, 0, 0)]));
        let exact = pose_at([0.0; 3], Quat::IDENTITY);
        assert!(!box_intersects_sim_range(
            exact,
            [0, 0, 0],
            [15, 15, 15],
            &forced_c1
        ));
        let forced_c0 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 0, 0)]));
        assert!(box_intersects_sim_range(
            exact,
            [0, 0, 0],
            [15, 15, 15],
            &forced_c0
        ));
        let forced_y1 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 1, 0)]));
        assert!(!box_intersects_sim_range(
            exact,
            [0, 0, 0],
            [15, 15, 15],
            &forced_y1
        ));

        // 旋转后的载具外接盒扩大到相邻区块。
        let turned = pose_at([16.0, 0.0, 16.0], Quat::about([0.0, 1.0, 0.0], 0.785));
        assert!(box_intersects_sim_range(
            turned,
            [-4, 0, -4],
            [4, 2, 4],
            &forced_c0
        ));
    }

    #[test]
    fn ring_intersection_rejects_far_rings_and_hollow_forced_centers() {
        let shape = RingShape::for_dimensions(480, 80).unwrap();
        let vertical = pose_at([0.0, 0.0, 0.0], Quat::IDENTITY);
        let far_player = SimRange::new(vec![ChunkPos::new(50, 0, 0)], 2, BTreeSet::new());
        assert!(!ring_intersects_sim_range(vertical, shape, &far_player));
        assert!(!ring_intersects_sim_range(
            vertical,
            shape,
            &SimRange::empty()
        ));

        let side_far = SimRange::new(vec![ChunkPos::new(0, 0, 10)], 2, BTreeSet::new());
        assert!(!ring_intersects_sim_range(vertical, shape, &side_far));

        // 强制加载环心空洞不得激活整座环，强制加载环甲板区块应激活。
        let hollow = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 0, 0)]));
        assert!(!ring_intersects_sim_range(vertical, shape, &hollow));
        let deck_y = (-(shape.radius() - shape.rim()) / 16.0).floor() as Coord;
        let on_deck = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, deck_y, 0)]));
        assert!(ring_intersects_sim_range(vertical, shape, &on_deck));

        // 水平摆放的大环：玩家在环心正下方且模拟半径够不到环壁时应冻结。
        let horizontal = pose_at(
            [0.0, 100.0, 0.0],
            Quat::about([1.0, 0.0, 0.0], std::f64::consts::FRAC_PI_2),
        );
        let center_small = SimRange::new(vec![ChunkPos::new(0, 0, 0)], 1, BTreeSet::new());
        assert!(!ring_intersects_sim_range(horizontal, shape, &center_small));
        let on_rim = SimRange::new(vec![ChunkPos::new(5, 0, 0)], 1, BTreeSet::new());
        assert!(ring_intersects_sim_range(horizontal, shape, &on_rim));
    }
}
