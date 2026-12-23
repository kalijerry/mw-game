//! F3 调试层：用细长方块画区块边界、碰撞盒与载具五大物理中心，混进画面的标记里。

use glam::{DVec3, Vec3};
use mw_play::{CenterKind, CenterPoint, VehicleCenterMarks};
use mw_scene::scene::Cube;
use mw_world::Coord;

const LINE: f32 = 0.05;
/// 区块边界柱的高度，以玩家为中心上下各一半。
const PILLAR: f32 = 48.;
const CURRENT: u32 = 0xffd23c;
const NEIGHBOUR: u32 = 0x3c8cff;
const HITBOX: u32 = 0xff4040;

/// 五大物理中心标记的高对比度独立配色。
const COLOR_COM: u32 = 0xffd23c;
const COLOR_COL: u32 = 0x38d8ff;
const COLOR_COT: u32 = 0xff7a28;
const COLOR_COB: u32 = 0x3ce682;
const COLOR_COD: u32 = 0xe058ff;
/// 受力方向箭头分段数。
const ARROW_SEGS: usize = 6;

fn bar(center: DVec3, size: [f32; 3], color: u32) -> Cube {
    bar_f64(center.to_array(), size, color)
}

fn bar_f64(center: [f64; 3], size: [f32; 3], color: u32) -> Cube {
    Cube {
        center,
        size,
        color,
        glow: 1.,
    }
}

/// 单个物理中心种类对应的配色。
#[must_use]
pub const fn center_color(kind: CenterKind) -> u32 {
    match kind {
        CenterKind::Com => COLOR_COM,
        CenterKind::Col => COLOR_COL,
        CenterKind::Cot => COLOR_COT,
        CenterKind::Cob => COLOR_COB,
        CenterKind::Cod => COLOR_COD,
    }
}

fn push_center(out: &mut Vec<Cube>, pt: CenterPoint) {
    let color = center_color(pt.kind);
    let (span, thick) = if pt.kind == CenterKind::Com {
        (0.95, 0.10)
    } else {
        (0.70, 0.07)
    };
    out.push(bar_f64(pt.world_pos, [span, thick, thick], color));
    out.push(bar_f64(pt.world_pos, [thick, span, thick], color));
    out.push(bar_f64(pt.world_pos, [thick, thick, span], color));
    if pt.kind == CenterKind::Com {
        out.push(bar_f64(pt.world_pos, [0.22, 0.22, 0.22], color));
    }
    if let Some(dir) = pt.force_dir {
        let len = (pt.magnitude.max(0.0).sqrt() * 0.06).clamp(0.9, 3.2);
        for step in 1..=ARROW_SEGS {
            let t = f64::from(len) * (step as f64 / ARROW_SEGS as f64);
            let pos = std::array::from_fn(|i| pt.world_pos[i] + f64::from(dir[i]) * t);
            let s = if step == ARROW_SEGS { 0.18 } else { 0.09 };
            out.push(bar_f64(pos, [s, s, s], color));
        }
    }
}

/// 生成载具五大物理中心（CoM/CoL/CoT/CoB/CoD）与受力方向箭头线框标记。
#[must_use]
pub fn vehicle_centers(vehicles: &[VehicleCenterMarks]) -> Vec<Cube> {
    let mut cubes = Vec::new();
    for v in vehicles {
        for pt in v.centers.iter().flatten() {
            push_center(&mut cubes, *pt);
        }
    }
    cubes
}

/// F3+G：玩家周围区块的竖直边界。当前区块四角画黄色，其余画蓝色。
pub fn chunk_borders(pos: DVec3) -> Vec<Cube> {
    let (cx, cz) = (
        (pos.x / 16.).floor() as Coord,
        (pos.z / 16.).floor() as Coord,
    );
    let mut cubes = Vec::new();
    for gx in (cx - 1)..=(cx + 2) {
        for gz in (cz - 1)..=(cz + 2) {
            let mine = (cx..=cx + 1).contains(&gx) && (cz..=cz + 1).contains(&gz);
            let center = DVec3::new(gx as f64 * 16., pos.y, gz as f64 * 16.);
            let color = if mine { CURRENT } else { NEIGHBOUR };
            cubes.push(bar(center, [LINE, PILLAR, LINE], color));
        }
    }
    cubes
}

/// 以脚下为原点、半宽 `radius`、高 `height` 的盒子框线。
fn frame(feet: DVec3, radius: f32, height: f32, color: u32) -> Vec<Cube> {
    let mid = feet + DVec3::Y * f64::from(height / 2.);
    let mut cubes = Vec::new();
    for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let c = mid + Vec3::new(sx * radius, 0., sz * radius).as_dvec3();
        cubes.push(bar(c, [LINE, height, LINE], color));
    }
    for y in [0., height] {
        for s in [-1., 1.] {
            let x = feet + Vec3::new(0., y, s * radius).as_dvec3();
            cubes.push(bar(x, [radius * 2., LINE, LINE], color));
            let z = feet + Vec3::new(s * radius, y, 0.).as_dvec3();
            cubes.push(bar(z, [LINE, LINE, radius * 2.], color));
        }
    }
    cubes
}

/// F3+B：玩家碰撞盒（红）和视线高度的一圈。
pub fn hitbox(feet: DVec3, radius: f32, height: f32, eye: f32) -> Vec<Cube> {
    let mut cubes = frame(feet, radius, height, HITBOX);
    cubes.push(bar(
        feet + DVec3::Y * f64::from(eye),
        [radius * 2., LINE, LINE],
        0x40ff40,
    ));
    cubes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_pillars_sit_on_chunk_corners() {
        let cubes = chunk_borders(DVec3::new(20., 70., -3.));
        assert_eq!(cubes.len(), 16);
        assert!(cubes
            .iter()
            .all(|c| c.center[0] % 16. == 0. && c.center[2] % 16. == 0.));
        // 玩家在区块 (1,-1)，当前区块的四个角是 x∈{16,32}, z∈{-16,0}。
        let yellow: Vec<_> = cubes.iter().filter(|c| c.color == CURRENT).collect();
        assert_eq!(yellow.len(), 4);
        for c in yellow {
            assert!([16., 32.].contains(&c.center[0]) && [-16., 0.].contains(&c.center[2]));
        }
    }

    #[test]
    fn hitbox_spans_the_body() {
        let cubes = hitbox(DVec3::new(0., 10., 0.), 0.3, 1.8, 1.62);
        let top = cubes
            .iter()
            .map(|c| c.center[1] + f64::from(c.size[1]) / 2.)
            .fold(f64::MIN, f64::max);
        let low = cubes
            .iter()
            .map(|c| c.center[1] - f64::from(c.size[1]) / 2.)
            .fold(f64::MAX, f64::min);
        assert!((top - 11.8).abs() < 0.1 && (low - 10.).abs() < 0.1);
    }

    #[test]
    fn five_centers_render_distinct_colors_and_force_arrows() {
        let mk = |kind, pos, force_dir, magnitude| {
            Some(CenterPoint {
                kind,
                world_pos: pos,
                force_dir,
                magnitude,
            })
        };
        let marks = [VehicleCenterMarks {
            space: 3,
            driving: true,
            centers: [
                mk(CenterKind::Com, [0.0, 70.0, 0.0], None, 80.0),
                mk(
                    CenterKind::Col,
                    [0.0, 71.0, 1.0],
                    Some([0.0, 1.0, 0.0]),
                    900.0,
                ),
                mk(
                    CenterKind::Cot,
                    [0.0, 70.0, -2.0],
                    Some([0.0, 0.0, -1.0]),
                    400.0,
                ),
                mk(CenterKind::Cob, [0.0, 69.0, 0.0], None, 0.0),
                mk(
                    CenterKind::Cod,
                    [0.0, 70.5, 0.5],
                    Some([0.0, 0.0, 1.0]),
                    120.0,
                ),
            ],
        }];
        let cubes = vehicle_centers(&marks);
        // 5 crosses * 3 + 1 CoM core + 3 force arrows * 6 = 34 cubes
        assert_eq!(cubes.len(), 34);
        let colors: std::collections::BTreeSet<u32> = cubes.iter().map(|c| c.color).collect();
        assert_eq!(colors.len(), 5);
        assert!(colors.contains(&COLOR_COM));
        assert!(colors.contains(&COLOR_COL));
        assert!(colors.contains(&COLOR_COT));
        assert!(colors.contains(&COLOR_COB));
        assert!(colors.contains(&COLOR_COD));
    }

    #[test]
    fn empty_vehicle_centers_produce_zero_cubes() {
        assert!(vehicle_centers(&[]).is_empty());
    }
}
