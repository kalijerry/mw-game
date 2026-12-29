//! 掉落物嵌入实心方块时的挤出脱困逻辑：按 6 邻格探测最近空位（优先 `+Y`），脱困后给予小幅初速。

use crate::drops::ItemDrop;
use crate::physics::{Field, FACE_EPS, RADIUS};
use mw_coord::Coord;

const R: f64 = RADIUS as f64;
const EPS: f64 = FACE_EPS as f64;
/// 挤出目标位相对阻挡面的额外退让余量，保证在 ±999 亿大坐标下仍严格脱离实心盒。
const EXIT_MARGIN: f64 = 2.0 * EPS;
/// 栅栏与关着的栅栏门向上超出格顶半格，采样候选格时向下多看这段距离。
const BARRIER_REACH: f64 = 0.5;
/// 脱困时沿挤出方向给予的小幅初速（格/秒）。
const EXTRUDE_SPEED: f32 = 1.2;

fn cell_of(pos: [f64; 3]) -> [Coord; 3] {
    pos.map(|v| v.floor() as Coord)
}

fn bounds_of(pos: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    (
        [pos[0] - R, pos[1] - R, pos[2] - R],
        [pos[0] + R, pos[1] + R, pos[2] + R],
    )
}

fn overlaps_deep(a_min: [f64; 3], a_max: [f64; 3], b_min: [f64; 3], b_max: [f64; 3]) -> bool {
    a_min[0] < b_max[0] - EPS
        && a_max[0] > b_min[0] + EPS
        && a_min[1] < b_max[1] - EPS
        && a_max[1] > b_min[1] + EPS
        && a_min[2] < b_max[2] - EPS
        && a_max[2] > b_min[2] + EPS
}

fn overlaps_open(a_min: [f64; 3], a_max: [f64; 3], b_min: [f64; 3], b_max: [f64; 3]) -> bool {
    a_min[0] < b_max[0]
        && a_max[0] > b_min[0]
        && a_min[1] < b_max[1]
        && a_max[1] > b_min[1]
        && a_min[2] < b_max[2]
        && a_max[2] > b_min[2]
}

fn for_each_world_box(
    field: &dyn Field,
    cell: [Coord; 3],
    mut visit: impl FnMut([f64; 3], [f64; 3]) -> bool,
) -> bool {
    let base = [cell[0] as f64, cell[1] as f64, cell[2] as f64];
    let corner = |v: [f32; 3]| [0, 1, 2].map(|i| base[i] + f64::from(v[i]));
    match field.boxes(cell) {
        None => field.solid(cell) && visit(base, [base[0] + 1.0, base[1] + 1.0, base[2] + 1.0]),
        Some(list) => list
            .into_iter()
            .any(|b| visit(corner(b.min), corner(b.max))),
    }
}

fn scan_overlaps(
    field: &dyn Field,
    pos: [f64; 3],
    deep: bool,
    mut on_hit: impl FnMut([Coord; 3], [f64; 3], [f64; 3]) -> bool,
) -> bool {
    let (p_min, p_max) = bounds_of(pos);
    let x0 = p_min[0].floor() as Coord;
    let x1 = p_max[0].floor() as Coord;
    let y0 = (p_min[1] - BARRIER_REACH).floor() as Coord;
    let y1 = p_max[1].floor() as Coord;
    let z0 = p_min[2].floor() as Coord;
    let z1 = p_max[2].floor() as Coord;
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let cell = [x, y, z];
                let hit = for_each_world_box(field, cell, |s_min, s_max| {
                    let hits = if deep {
                        overlaps_deep(p_min, p_max, s_min, s_max)
                    } else {
                        overlaps_open(p_min, p_max, s_min, s_max)
                    };
                    hits && on_hit(cell, s_min, s_max)
                });
                if hit {
                    return true;
                }
            }
        }
    }
    false
}

fn has_overlap(field: &dyn Field, pos: [f64; 3]) -> bool {
    scan_overlaps(field, pos, false, |_, _, _| true)
}

fn apply_escape_vel(d: &mut ItemDrop, axis: usize, sign: f64) {
    if sign > 0.0 {
        d.vel[axis] = d.vel[axis].max(EXTRUDE_SPEED);
    } else {
        d.vel[axis] = d.vel[axis].min(-EXTRUDE_SPEED);
    }
}

/// 仅与邻格盒子轻度穿插时，沿最小穿透轴直接退回当前格。
fn try_nudge_out(
    d: &mut ItemDrop,
    field: &dyn Field,
    box_min: [f64; 3],
    box_max: [f64; 3],
) -> bool {
    let mut shifts: [(f64, usize, f64, f64); 6] = [
        (
            box_max[1] + R + EXIT_MARGIN - d.pos[1],
            1,
            1.0,
            box_max[1] + R + EXIT_MARGIN,
        ),
        (
            box_max[0] + R + EXIT_MARGIN - d.pos[0],
            0,
            1.0,
            box_max[0] + R + EXIT_MARGIN,
        ),
        (
            d.pos[0] - (box_min[0] - R - EXIT_MARGIN),
            0,
            -1.0,
            box_min[0] - R - EXIT_MARGIN,
        ),
        (
            box_max[2] + R + EXIT_MARGIN - d.pos[2],
            2,
            1.0,
            box_max[2] + R + EXIT_MARGIN,
        ),
        (
            d.pos[2] - (box_min[2] - R - EXIT_MARGIN),
            2,
            -1.0,
            box_min[2] - R - EXIT_MARGIN,
        ),
        (
            d.pos[1] - (box_min[1] - R - EXIT_MARGIN),
            1,
            -1.0,
            box_min[1] - R - EXIT_MARGIN,
        ),
    ];
    shifts.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (dist, axis, sign, val) in shifts {
        if dist <= 0.0 {
            continue;
        }
        let mut target = d.pos;
        target[axis] = val;
        if !has_overlap(field, target) {
            d.pos = target;
            apply_escape_vel(d, axis, sign);
            return true;
        }
    }
    false
}

/// 按 `+Y` 优先、水平 4 向按距格面由近到远、最后 `-Y` 的顺序构造 6 邻格探测序列。
fn ordered_dirs(pos: [f64; 3], here: [Coord; 3]) -> [[Coord; 3]; 6] {
    let mut horiz: [([Coord; 3], f64); 4] = [
        ([1, 0, 0], (here[0] as f64 + 1.0) - pos[0]),
        ([-1, 0, 0], pos[0] - here[0] as f64),
        ([0, 0, 1], (here[2] as f64 + 1.0) - pos[2]),
        ([0, 0, -1], pos[2] - here[2] as f64),
    ];
    horiz.sort_by(|a, b| a.1.total_cmp(&b.1));
    [
        [0, 1, 0],
        horiz[0].0,
        horiz[1].0,
        horiz[2].0,
        horiz[3].0,
        [0, -1, 0],
    ]
}

fn neighbor_face_target(
    pos: [f64; 3],
    here: [Coord; 3],
    dir: [Coord; 3],
) -> ([f64; 3], usize, f64) {
    let mut target = pos;
    let mut active_axis = 1;
    let mut active_sign = 1.0;
    for axis in 0..3 {
        let base = here[axis] as f64;
        if dir[axis] != 0 {
            active_axis = axis;
            if dir[axis] > 0 {
                active_sign = 1.0;
                target[axis] = base + 1.0 + R + EXIT_MARGIN;
            } else {
                active_sign = -1.0;
                target[axis] = base - R - EXIT_MARGIN;
            }
        } else {
            target[axis] = pos[axis].clamp(base + R + EXIT_MARGIN, base + 1.0 - R - EXIT_MARGIN);
        }
    }
    (target, active_axis, active_sign)
}

/// 检测并尝试将嵌入实心方块的掉落物挤出；成功脱困返回 `true`（由调用方唤醒休眠）。
pub(crate) fn depenetrate(d: &mut ItemDrop, field: &dyn Field) -> bool {
    if !d.pos.iter().all(|v| v.is_finite()) {
        return false;
    }
    let here = cell_of(d.pos);
    let mut embedded = false;
    let mut here_blocked = false;
    let mut first_box: Option<([f64; 3], [f64; 3])> = None;
    scan_overlaps(field, d.pos, true, |cell, s_min, s_max| {
        embedded = true;
        if cell == here {
            here_blocked = true;
        }
        if first_box.is_none() {
            first_box = Some((s_min, s_max));
        }
        here_blocked
    });
    if !embedded {
        return false;
    }
    if !here_blocked {
        if let Some((b_min, b_max)) = first_box {
            if try_nudge_out(d, field, b_min, b_max) {
                return true;
            }
        }
    }
    for dir in ordered_dirs(d.pos, here) {
        let (Some(nx), Some(ny), Some(nz)) = (
            here[0].checked_add(dir[0]),
            here[1].checked_add(dir[1]),
            here[2].checked_add(dir[2]),
        ) else {
            continue;
        };
        let (face_target, axis, sign) = neighbor_face_target(d.pos, here, dir);
        if !has_overlap(field, face_target) {
            d.pos = face_target;
            apply_escape_vel(d, axis, sign);
            return true;
        }
        let center_target = [nx as f64 + 0.5, ny as f64 + 0.5, nz as f64 + 0.5];
        if !has_overlap(field, center_target) {
            d.pos = center_target;
            apply_escape_vel(d, axis, sign);
            return true;
        }
    }
    false
}
