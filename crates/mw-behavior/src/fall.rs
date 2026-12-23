//! 脚下空了就往下掉。与有没有目标、谁在玩无关。
//!
//! 重力取底座统一物理的主世界基准（`mw_physics`），竖直速度由宿主记在位姿里。
//! 按梯形积分，匀加速段与解析解一致，单步和分步推进落点相同。

use crate::steer::Cells;
use mw_coord::Coord;

/// 重力加速度，毫米每二次方秒。全底座唯一来源。
pub const GRAVITY_MM_S2: i64 = (mw_physics::DEFAULT_BASE_GRAVITY * 1_000.0) as i64;
/// 下落终端速度，毫米每秒。
pub const TERMINAL_FALL_MM_S: i64 = 55_000;

/// 脚在 `feet_mm`、竖直速度 `vy_mm_s`（向下为负）的身体下落 `dt_ms` 后的脚位与竖直速度。
/// 脚下是固体就停在它的顶上，是液体就停在那一格顶上、速度归零；区块没载入时原地不动。只看脚心所在的一列。
pub fn fall(cells: &Cells<'_>, feet_mm: [Coord; 3], vy_mm_s: i32, dt_ms: u64) -> ([Coord; 3], i32) {
    let dt = dt_ms as i64;
    let vy = i64::from(vy_mm_s);
    let next = (vy - GRAVITY_MM_S2 * dt / 1_000).max(-TERMINAL_FALL_MM_S);
    let drop_mm = (-(vy + next) * dt / 2_000).max(0);
    let (x, z) = (feet_mm[0].div_euclid(1_000), feet_mm[2].div_euclid(1_000));
    let mut y = i64::from(feet_mm[1]);
    let end = y - drop_mm;
    let mut landed = drop_mm == 0 && next >= 0;
    while y > end {
        let below = (y - 1).div_euclid(1_000);
        match cells([x, below as Coord, z]) {
            Some(c) if !c.solid && !c.liquid => y = (below * 1_000).max(end),
            // 不满一格的固体：先落到它的顶上。
            Some(c) if !c.liquid && y > below * 1_000 + i64::from(c.top_mm) => {
                y = (below * 1_000 + i64::from(c.top_mm)).max(end);
            }
            _ => {
                landed = true;
                break;
            }
        }
    }
    let speed = if landed { 0 } else { next as i32 };
    ([feet_mm[0], y as Coord, feet_mm[2]], speed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;
    use mw_coord::Coord;

    fn floor_at(top: Coord) -> impl Fn([Coord; 3]) -> Option<Cell> {
        move |p| Some(Cell::whole(p[1] < top, false))
    }

    #[test]
    fn free_fall_matches_the_shared_gravity_and_lands_on_the_floor() {
        let g = floor_at(2);
        let (mut at, mut vy) = ([500, 40_000, 500], 0);
        for _ in 0..10 {
            (at, vy) = fall(&g, at, vy, 50);
        }
        // 半秒：速度 gt，位移 gt²/2。
        assert_eq!(i64::from(vy), -GRAVITY_MM_S2 / 2);
        assert_eq!(i64::from(40_000 - at[1]), GRAVITY_MM_S2 / 8);
        for _ in 0..100 {
            (at, vy) = fall(&g, at, vy, 50);
        }
        assert_eq!((at, vy), ([500, 2_000, 500], 0));
    }

    #[test]
    fn a_low_plate_catches_at_its_own_height() {
        let plate = |p: [Coord; 3]| Some(Cell::up_to(if p[1] == 3 { 250 } else { 0 }));
        let (mut at, mut vy) = ([500, 5_000, 500], 0);
        for _ in 0..40 {
            (at, vy) = fall(&plate, at, vy, 50);
        }
        assert_eq!((at, vy), ([500, 3_250, 500], 0));
    }

    #[test]
    fn unloaded_ground_holds_and_liquid_catches() {
        let none = |_: [Coord; 3]| None;
        assert_eq!(fall(&none, [0, 9_500, 0], -3_000, 50), ([0, 9_500, 0], 0));
        let water = |p: [Coord; 3]| Some(Cell::whole(false, p[1] < 5));
        assert_eq!(fall(&water, [0, 5_100, 0], -3_000, 50), ([0, 5_000, 0], 0));
    }
}
