//! 在空间里自己走动：规则与主世界的闲逛相同，看的是空间里的方块，不会走出甲板边缘。
use crate::roll::Walker;
use glam::DVec3;
use mw_behavior::{graze, Cell, Senses, Wanderer};
use mw_player::collide::{any_solid, cell_boxes, Aabb};
use mw_player::{CellVec, VoxelView};

/// 多久想一次往哪走，毫秒。
pub(crate) const THINK_MS: u64 = 50;

/// 这一刻想怎么走。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wish {
    /// 沿格子 x、z 的速度，格每秒。
    pub pace: [f64; 2],
    pub yaw_mdeg: i32,
    /// 要跨上去的台阶顶。
    pub step: Option<f64>,
}

/// 站在 `at` 的 `who` 接下来想往哪走。
pub(crate) fn think(
    who: &Walker,
    seed: u64,
    now_ms: u64,
    at: [f64; 3],
    yaw_mdeg: i32,
    view: &dyn VoxelView,
) -> Wish {
    let still = Wish {
        yaw_mdeg,
        ..Wish::default()
    };
    if who.speed_mm_s <= 0 {
        return still;
    }
    let walker = Wanderer {
        seed,
        id: who.id,
        speed_mm_s: who.speed_mm_s,
        half_width_mm: (who.build.radius * 1_000.0) as i32,
    };
    let cells = |[x, y, z]: [mw_coord::Coord; 3]| Some(cell(view, CellVec::new(x, y, z)));
    let feet = at.map(|v| (v * 1_000.0).round() as mw_coord::Coord);
    let senses = Senses::default();
    let (to, yaw_mdeg) = graze(walker, senses, now_ms, THINK_MS, feet, yaw_mdeg, &cells);
    let moved = [0, 1, 2].map(|a| f64::from(mw_coord::delta(to[a], feet[a])) / 1_000.0);
    let rate = 1_000.0 / THINK_MS as f64;
    Wish {
        pace: [moved[0] * rate, moved[2] * rate],
        yaw_mdeg,
        step: (moved[1] > 0.01).then_some(at[1] + moved[1]),
    }
}

/// 抬脚跨上前面的台阶；上面没有地方站就不动。
pub(crate) fn climb(at: &mut [f64; 3], wish: &Wish, who: &Walker, view: &dyn VoxelView) {
    let Some(top) = wish.step else { return };
    let secs = THINK_MS as f64 / 1_000.0;
    let to = [
        at[0] + wish.pace[0] * secs,
        top + 0.002,
        at[2] + wish.pace[1] * secs,
    ];
    let hull = Aabb::from_feet(DVec3::from(to), who.build.radius, who.build.height);
    if !any_solid(view, &hull) {
        *at = to;
    }
}

fn cell(view: &dyn VoxelView, c: CellVec) -> Cell {
    if view.medium(c).is_liquid() {
        return Cell::whole(false, true);
    }
    let tops = cell_boxes(view, c).into_iter().map(|b| b.max.y);
    let top = tops.fold(0.0, f64::max);
    if top > 1.0 {
        // 栏杆这类比一格还高的，不让往上踩。
        return Cell::whole(true, true);
    }
    Cell::up_to((top * 1_000.0) as i32)
}
