//! 纯整数分轴 AABB 碰撞与击退物理步进。
//!
//! 拆出自 `knockback.rs` 以保持单文件精简；单机与独立服务端共用同一套整数毫米碰撞判定，
//! 确保击退、追击贴墙或预重叠墙边时都不会把生物推进或穿过实心方块。

use crate::knockback::{
    KNOCKBACK_GRAVITY_MM_S2, KNOCKBACK_GROUND_FRICTION_MM_S2, TERMINAL_FALL_MM_S,
};
use mw_coord::{coord, Coord};

/// 按格查方块从格底往上挡到多高，毫米：0 是空处，1000 是整格，没载入返回 `None`。
pub(crate) type Tops<'a> = &'a dyn Fn([Coord; 3]) -> Option<i32>;

/// 这一格挡人的部分顶在多高，毫米；空处返回 `None`。
fn top_of(tops: Tops<'_>, cell: [Coord; 3]) -> Option<i64> {
    // 未加载的区块按整格阻挡处理，防止生物被击退进未载入区域。
    let top = tops(cell).unwrap_or(1_000);
    (top > 0).then(|| i64::from(cell[1]) * 1_000 + i64::from(top))
}

/// 半宽 `hw` 的身体在 `pos` 是否踩在方块顶上；区块没载入按踩着算。
pub fn on_ground(pos: [Coord; 3], hw: i32, tops: Tops<'_>) -> bool {
    let hw = coord(hw);
    let below_y = (pos[1] - 1).div_euclid(1_000);
    let x0 = (pos[0] - hw).div_euclid(1_000);
    let x1 = (pos[0] + hw - 1).div_euclid(1_000);
    let z0 = (pos[2] - hw).div_euclid(1_000);
    let z1 = (pos[2] + hw - 1).div_euclid(1_000);
    for x in x0..=x1 {
        for z in z0..=z1 {
            if top_of(tops, [x, below_y, z]) == Some(i64::from(pos[1])) {
                return true;
            }
        }
    }
    false
}

/// 沿单轴扫描位移 `delta`（毫米），遇实心格停在面外并返回 `true`。
///
/// 扫描范围包含当前前沿所在格（`old_max` / `old_min`）：
/// - 若生物中心在墙外但身体边缘已预重叠墙格，则贴回墙面外侧并清零该轴速度；
/// - 若生物中心已埋入实心格内，则原地阻停而非向外瞬移。
pub(crate) fn sweep_axis(
    pos: &mut [Coord; 3],
    axis: usize,
    delta: i64,
    hw: i32,
    height: i32,
    tops: Tops<'_>,
) -> bool {
    if delta == 0 {
        return false;
    }
    let (hw, height) = (coord(hw), coord(height));
    let (lo, hi) = if axis == 1 { (0, height) } else { (-hw, hw) };
    let r = |ax: usize| {
        let (a, b) = if ax == 1 { (0, height) } else { (-hw, hw) };
        (pos[ax] + a).div_euclid(1_000)..=(pos[ax] + b - 1).div_euclid(1_000)
    };
    let [o1, o2] = match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let (r1, r2) = (r(o1), r(o2));
    let cur = pos[axis];
    let target = i64::from(cur) + delta;
    let feet = i64::from(pos[1]);
    // 第 `c` 排里挡人部分的顶，只看比脚高的；往下扫时改看脚下的，取最高。
    let highest = |c: Coord, below: bool| {
        let cells = r1.clone().flat_map(|a| r2.clone().map(move |b| (a, b)));
        cells
            .filter_map(|(a, b)| {
                let mut cell = [0; 3];
                cell[axis] = c;
                cell[o1] = a;
                cell[o2] = b;
                top_of(tops, cell)
            })
            .filter(|&top| (top <= feet) == below)
            .max()
    };
    let check = |c: Coord| highest(c, false).is_some();
    if delta > 0 {
        let old_max = (cur + hi - 1).div_euclid(1_000);
        let new_max = (target + i64::from(hi) - 1).div_euclid(1_000) as Coord;
        for c in old_max..=new_max {
            if check(c) {
                if c > old_max {
                    pos[axis] = c * 1_000 - hi;
                } else if axis != 1 && cur.div_euclid(1_000) < c {
                    // 仅身体边缘探入相邻墙格：退回墙面外侧，避免继续穿墙。
                    pos[axis] = c * 1_000 - hi;
                }
                // 若中心已在实心格内或头顶已卡住，则保持原位不继续深入也不向下挤进地面。
                return true;
            }
        }
    } else if axis == 1 {
        let cur_cell = cur.div_euclid(1_000);
        let center_cell = [pos[0].div_euclid(1_000), cur_cell, pos[2].div_euclid(1_000)];
        if top_of(tops, center_cell).is_some_and(|top| top > feet) {
            // 脚心已埋入实心格内：阻止继续向下穿透方块。
            return true;
        }
        let last = target.div_euclid(1_000) as Coord;
        for c in (last..=cur_cell).rev() {
            if let Some(top) = highest(c, true).filter(|&top| top > target) {
                pos[1] = top as Coord;
                return true;
            }
        }
    } else {
        let old_min = (cur + lo).div_euclid(1_000);
        let new_min = (target + i64::from(lo)).div_euclid(1_000) as Coord;
        for c in (new_min..=old_min).rev() {
            if check(c) {
                if c < old_min || cur.div_euclid(1_000) > c {
                    pos[axis] = (c + 1) * 1_000 - lo;
                }
                return true;
            }
        }
    }
    pos[axis] = target.clamp(i64::from(Coord::MIN), i64::from(Coord::MAX)) as Coord;
    false
}

/// 推进一次击退物理子步（纯整数）：分轴 AABB 碰撞、重力抛物线与落地摩擦衰减。
///
/// 返回 `(新脚位毫米, 新速度毫米每秒, 是否落地)`。
pub fn step_knockback_body(
    pos_mm: [Coord; 3],
    vel_mm_s: [i32; 3],
    half_width_mm: i32,
    height_mm: i32,
    dt_ms: u64,
    tops: impl Fn([Coord; 3]) -> Option<i32>,
) -> ([Coord; 3], [i32; 3], bool) {
    let dt = dt_ms as i64;
    let mut pos = pos_mm;
    let (mut vx, mut vy, mut vz) = (
        i64::from(vel_mm_s[0]),
        i64::from(vel_mm_s[1]),
        i64::from(vel_mm_s[2]),
    );
    let was_grounded = on_ground(pos, half_width_mm, &tops);
    let dy = if was_grounded && vy <= 0 {
        let speed_sq = i128::from(vx) * i128::from(vx) + i128::from(vz) * i128::from(vz);
        let drop = KNOCKBACK_GROUND_FRICTION_MM_S2 * dt / 1_000;
        if speed_sq <= i128::from(drop) * i128::from(drop) {
            vx = 0;
            vz = 0;
        } else {
            let speed = (speed_sq as u128).isqrt() as i128;
            let next = speed - i128::from(drop);
            vx = (i128::from(vx) * next / speed) as i64;
            vz = (i128::from(vz) * next / speed) as i64;
        }
        vy = 0;
        0
    } else {
        let next_vy = (vy - KNOCKBACK_GRAVITY_MM_S2 * dt / 1_000).max(-TERMINAL_FALL_MM_S);
        let step_y = (vy + next_vy) * dt / 2_000;
        vy = next_vy;
        step_y
    };
    let dx = vx * dt / 1_000;
    let dz = vz * dt / 1_000;
    if sweep_axis(&mut pos, 0, dx, half_width_mm, height_mm, &tops) {
        vx = 0;
    }
    if sweep_axis(&mut pos, 2, dz, half_width_mm, height_mm, &tops) {
        vz = 0;
    }
    if sweep_axis(&mut pos, 1, dy, half_width_mm, height_mm, &tops) {
        vy = 0;
    }
    let grounded = vy <= 0 && on_ground(pos, half_width_mm, &tops);
    (pos, [vx as i32, vy as i32, vz as i32], grounded)
}

/// 沿水平 X/Z 分轴扫描一步位移，供生物追击时贴墙滑动且不将 `±half_width_mm` 身体探入墙内。
pub fn sweep_horizontal(
    pos_mm: [Coord; 3],
    dx_mm: i64,
    dz_mm: i64,
    half_width_mm: i32,
    height_mm: i32,
    tops: impl Fn([Coord; 3]) -> Option<i32>,
) -> [Coord; 3] {
    let mut pos = pos_mm;
    sweep_axis(&mut pos, 0, dx_mm, half_width_mm, height_mm, &tops);
    sweep_axis(&mut pos, 2, dz_mm, half_width_mm, height_mm, &tops);
    pos
}
