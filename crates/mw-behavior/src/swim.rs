//! 掉进水里：身子沉到水面下一截浮着，朝最近的岸划过去，够得着就爬上去。
//! 浮沉走 [`float`]，划水由 [`crate::wander`] 和 [`crate::graze`] 接手，宿主不用另外分支。

use crate::steer::{standable_feet, standable_mm, Cells};
use crate::{fall, heading_of, Heading};
use mw_coord::{coord, Coord};

/// 在水里上浮和下沉的速度，毫米每秒。
const BOB_MM_S: i64 = 800;
/// 划水最快多快，毫米每秒。
const SWIM_MM_S: i64 = 1_000;
/// 多远以内的岸看得见，格。
const SHORE_REACH: i32 = 16;
/// 往上找水面最多几格。
const DEPTH_REACH: i32 = 32;

fn liquid(cells: &Cells<'_>, p: [Coord; 3]) -> bool {
    cells(p).is_some_and(|c| c.liquid)
}

/// 脚位在水里（或正踩在水面上）时，返回所在这一柱水最上面那格的高度。
fn top_water(cells: &Cells<'_>, feet_mm: [Coord; 3]) -> Option<Coord> {
    let [x, z] = [feet_mm[0], feet_mm[2]].map(|v| v.div_euclid(1_000));
    let mut y = [feet_mm[1], feet_mm[1] - 1]
        .map(|v| v.div_euclid(1_000))
        .into_iter()
        .find(|&y| liquid(cells, [x, y, z]))?;
    for _ in 0..DEPTH_REACH {
        if !liquid(cells, [x, y + 1, z]) {
            break;
        }
        y += 1;
    }
    Some(y)
}

/// 脚位 `feet_mm` 是否在水里（或正踩在水面上）。
pub fn wet(cells: &Cells<'_>, feet_mm: [Coord; 3]) -> bool {
    top_water(cells, feet_mm).is_some()
}

/// 生物的竖直运动：陆地和空中同 [`fall`]；碰到水就沉到脚在水面下 `draft_mm`（1 到 1000）处浮着。
/// 返回新脚位和竖直速度。
pub fn float(
    cells: &Cells<'_>,
    feet_mm: [Coord; 3],
    vy_mm_s: i32,
    dt_ms: u64,
    draft_mm: i32,
) -> ([Coord; 3], i32) {
    let Some(top) = top_water(cells, feet_mm) else {
        return fall(cells, feet_mm, vy_mm_s, dt_ms);
    };
    let target = (top + 1) * 1_000 - coord(draft_mm.clamp(1, 1_000));
    let reach = coord((BOB_MM_S * dt_ms as i64 / 1_000) as i32);
    let y = feet_mm[1] + (target - feet_mm[1]).clamp(-reach, reach);
    ([feet_mm[0], y, feet_mm[2]], 0)
}

/// 最近的能爬上去的岸（格坐标 `[x, z]`）：岸面最多比水面高一格。
fn shore(cells: &Cells<'_>, x: Coord, z: Coord, top: Coord) -> Option<[Coord; 2]> {
    (1..=SHORE_REACH).find_map(|r| {
        (-r..=r)
            .flat_map(|a| [[a, -r], [a, r], [-r, a], [r, a]])
            .filter(|&[dx, dz]| {
                standable_feet(cells, x + coord(dx), z + coord(dz), top + 2, 2).is_some()
            })
            .min_by_key(|&[dx, dz]| (dx * dx + dz * dz, dx, dz))
            .map(|[dx, dz]| [x + coord(dx), z + coord(dz)])
    })
}

/// 在水里时这一步划到哪、面朝哪；不在水里返回 `None`。附近没有岸就原地浮着。
pub(crate) fn swim(
    cells: &Cells<'_>,
    feet_mm: [Coord; 3],
    yaw_mdeg: i32,
    speed_mm_s: i64,
    dt_ms: u64,
) -> Option<([Coord; 3], i32)> {
    let top = top_water(cells, feet_mm)?;
    let [x, z] = [feet_mm[0], feet_mm[2]].map(|v| v.div_euclid(1_000));
    let still = Some((feet_mm, yaw_mdeg));
    let Some([sx, sz]) = shore(cells, x, z, top) else {
        return still;
    };
    let toward = |cell: Coord, at: Coord| i64::from(cell) * 1_000 + 500 - i64::from(at);
    let Some(want) = heading_of(toward(sx, feet_mm[0]), toward(sz, feet_mm[2])) else {
        return still;
    };
    let length = speed_mm_s.min(SWIM_MM_S) * dt_ms as i64 / 1_000;
    let step = |h: Heading| {
        let [dx, dz] = h.dir();
        let nx = (i64::from(feet_mm[0]) + dx * length / 1_000) as Coord;
        let nz = (i64::from(feet_mm[2]) + dz * length / 1_000) as Coord;
        let (cx, cz) = (nx.div_euclid(1_000), nz.div_euclid(1_000));
        let y = if liquid(cells, [cx, top, cz]) {
            feet_mm[1]
        } else {
            standable_mm(cells, cx, cz, top + 2, 2)?
        };
        Some(([nx, y, nz], h.yaw_mdeg()))
    };
    [0, 2, -2, 4, -4]
        .into_iter()
        .find_map(|by| step(want.turned(by)))
        .or(still)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;

    /// 池底在 y < 2，水填到 y = 4；`x >= 6` 是高出水面 `rise` 格的岸。
    fn pond(rise: Coord) -> impl Fn([Coord; 3]) -> Option<Cell> {
        move |p| {
            let land = p[1] < 2 || (p[0] >= 6 && p[1] < 5 + rise);
            Some(Cell::whole(land, !land && p[1] < 5))
        }
    }

    fn run(cells: &Cells<'_>, mut at: [Coord; 3], steps: u32) -> [Coord; 3] {
        let (mut vy, mut yaw) = (0, 0);
        for _ in 0..steps {
            if let Some((next, y)) = swim(cells, at, yaw, 800, 50) {
                (at, yaw) = (next, y);
            }
            (at, vy) = float(cells, at, vy, 50, 600);
        }
        at
    }

    #[test]
    fn it_sinks_in_and_floats_instead_of_standing_on_the_water() {
        // 四面没有岸：从半空掉进去，停在水面下 600 毫米。
        let sea = |p: [Coord; 3]| Some(Cell::whole(p[1] < 2, (2..5).contains(&p[1])));
        assert_eq!(run(&sea, [500, 9_000, 500], 200), [500, 4_400, 500]);
        // 沉在水底的浮上来。
        assert_eq!(run(&sea, [500, 2_000, 500], 200), [500, 4_400, 500]);
    }

    #[test]
    fn it_swims_to_the_bank_and_climbs_out() {
        for rise in [0, 1] {
            let at = run(&pond(rise), [500, 5_000, 500], 400);
            assert!(at[0] >= 6_000 && at[1] == (5 + rise) * 1_000, "{at:?}");
        }
    }

    #[test]
    fn a_wall_too_high_to_climb_keeps_it_afloat() {
        assert_eq!(run(&pond(3), [500, 4_400, 500], 100), [500, 4_400, 500]);
    }
}
