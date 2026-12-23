//! 朝一个方向走一小步：能走就走，前面是墙或悬崖就往两边找路。

use crate::Heading;
use mw_coord::{coord, Coord};

/// 一格的通行属性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 是否固体。
    pub solid: bool,
    /// 是否液体。
    pub liquid: bool,
    /// 固体从格底往上挡到多高，毫米；整格是 1000。不是固体时不看。
    pub top_mm: i32,
}

impl Cell {
    /// 整格的固体、液体或空处。
    pub const fn whole(solid: bool, liquid: bool) -> Self {
        Self {
            solid,
            liquid,
            top_mm: 1_000,
        }
    }

    /// 只挡到 `top_mm` 高的固体；0 是空处。
    pub const fn up_to(top_mm: i32) -> Self {
        Self {
            solid: top_mm > 0,
            liquid: false,
            top_mm,
        }
    }

    /// 从格底往上挡住身体多高，毫米；液体按整格挡，空处是 0。
    pub const fn blocks_mm(&self) -> i32 {
        match self {
            Self { liquid: true, .. } => 1_000,
            Self { solid: true, .. } => self.top_mm,
            _ => 0,
        }
    }
}

/// 按格查地形；区块没载入返回 `None`。
pub type Cells<'a> = dyn Fn([Coord; 3]) -> Option<Cell> + 'a;

/// 身前多远就开始探路，加在半身宽上，毫米。
const LOOK_AHEAD_MM: i64 = 250;

/// 走一步要用到的数。
#[derive(Clone, Copy, Debug)]
pub struct Stride {
    /// 半身宽。
    pub half_width_mm: i32,
    /// 这一步走多远。
    pub length_mm: i64,
    /// 最多肯往下走几格。
    pub drop: i32,
}

fn open(cells: &Cells<'_>, p: [Coord; 3]) -> bool {
    cells(p).is_some_and(|c| !c.solid && !c.liquid)
}

/// 在 `x`、`z` 这一列里，从 `top_y` 往下找最多 `depth` 格，返回第一处能站的脚位：
/// 脚下是固体，脚和头两格都空。脚下那格不满时，实际高度见 [`standable_mm`]。
pub fn standable_feet(
    cells: &Cells<'_>,
    x: Coord,
    z: Coord,
    top_y: Coord,
    depth: i32,
) -> Option<[Coord; 3]> {
    (0..=depth).map(|d| top_y - coord(d)).find_map(|y| {
        let floor = cells([x, y - 1, z])?;
        let ok =
            floor.solid && !floor.liquid && open(cells, [x, y, z]) && open(cells, [x, y + 1, z]);
        ok.then_some([x, y, z])
    })
}

/// 同 [`standable_feet`]，返回脚踩着的实际高度，毫米。
pub fn standable_mm(
    cells: &Cells<'_>,
    x: Coord,
    z: Coord,
    top_y: Coord,
    depth: i32,
) -> Option<Coord> {
    let [_, y, _] = standable_feet(cells, x, z, top_y, depth)?;
    let floor = cells([x, y - 1, z])?;
    Some((y - 1) * 1_000 + coord(floor.top_mm))
}

/// 检查身体水平占格 `±half_width_mm` 在 `feet_mm` 处是否避开墙体与液体。
///
/// 脚底同层（`y0`）若为可一步踏上的单格台阶（上方 `y0 + 1`、`y0 + 2` 畅通）则放行，
/// 其余两格墙、悬挑顶板与不可站立障碍均阻挡，避免游走或绕行时把身体探入实心方块。
fn wall_clear(cells: &Cells<'_>, feet_mm: [Coord; 3], half_width_mm: i32) -> bool {
    if half_width_mm <= 0 {
        return true;
    }
    let hw = coord(half_width_mm);
    let feet = i64::from(feet_mm[1]);
    let y0 = feet_mm[1].div_euclid(1_000);
    let x0 = (feet_mm[0] - hw).div_euclid(1_000);
    let x1 = (feet_mm[0] + hw - 1).div_euclid(1_000);
    let z0 = (feet_mm[2] - hw).div_euclid(1_000);
    let z1 = (feet_mm[2] + hw - 1).div_euclid(1_000);
    for x in x0..=x1 {
        for z in z0..=z1 {
            let Some(low) = cells([x, y0, z]) else {
                return false;
            };
            if low.liquid || !open(cells, [x, y0 + 1, z]) {
                return false;
            }
            let low_blocks = low.solid && i64::from(y0) * 1_000 + i64::from(low.top_mm) > feet;
            if low_blocks && !open(cells, [x, y0 + 2, z]) {
                return false;
            }
        }
    }
    true
}

/// 脚在 `feet_mm`，朝 `heading` 走一步后落在哪；走不过去返回 `None`。
fn try_step(
    cells: &Cells<'_>,
    feet_mm: [Coord; 3],
    heading: Heading,
    s: Stride,
) -> Option<[Coord; 3]> {
    let y = feet_mm[1].div_euclid(1_000);
    let [dx, dz] = heading.dir();
    let at = |reach: i64| {
        [
            i64::from(feet_mm[0]) + dx * reach / 1_000,
            i64::from(feet_mm[2]) + dz * reach / 1_000,
        ]
        .map(|v| v as Coord)
    };
    let ground = |[x, z]: [Coord; 2]| {
        standable_mm(
            cells,
            x.div_euclid(1_000),
            z.div_euclid(1_000),
            y + 1,
            s.drop + 1,
        )
    };
    ground(at(s.length_mm + i64::from(s.half_width_mm) + LOOK_AHEAD_MM))?;
    let next = at(s.length_mm);
    let ground_mm = ground(next)?;
    // 悬空时不能往上攀；脚下变低时不瞬移下去，保持高度交给重力。
    let standing = || {
        feet_mm[1].rem_euclid(1_000) == 0 || ground([feet_mm[0], feet_mm[2]]) == Some(feet_mm[1])
    };
    if ground_mm > feet_mm[1] && !standing() {
        return None;
    }
    let landed = [next[0], ground_mm.max(feet_mm[1]), next[1]];
    wall_clear(cells, landed, s.half_width_mm).then_some(landed)
}

/// 想朝 `want` 走：依次试正前方、两侧 45、90、135 度，返回新脚位和实际朝向。
/// 两侧里先试离当前朝向 `facing` 近的一侧，绕障碍时不会左右来回摆。全走不通返回 `None`。
pub fn steer(
    cells: &Cells<'_>,
    feet_mm: [Coord; 3],
    facing: Heading,
    want: Heading,
    stride: Stride,
) -> Option<([Coord; 3], Heading)> {
    let side = if want.delta(facing) < 0 { -1 } else { 1 };
    [0, 2, -2, 4, -4, 6, -6].into_iter().find_map(|by| {
        let heading = want.turned(by * side);
        try_step(cells, feet_mm, heading, stride).map(|p| (p, heading))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::Coord;

    const STRIDE: Stride = Stride {
        half_width_mm: 350,
        length_mm: 100,
        drop: 1,
    };
    const SOLID: Cell = Cell::whole(true, false);
    const AIR: Cell = Cell::whole(false, false);

    /// 地面在 y < 5；`x >= 3` 的地方按 `edit` 改。
    fn world(edit: fn(Coord) -> Option<Cell>) -> impl Fn([Coord; 3]) -> Option<Cell> {
        move |p| {
            if p[0] >= 3 {
                if let Some(c) = edit(p[1]) {
                    return Some(c);
                }
            }
            Some(if p[1] < 5 { SOLID } else { AIR })
        }
    }

    fn east(cells: &Cells<'_>) -> ([Coord; 3], Heading) {
        let east = Heading::new(4);
        steer(cells, [2_500, 5_000, 500], east, east, STRIDE).expect("有路")
    }

    #[test]
    fn open_ground_goes_straight_and_one_step_up_is_climbed() {
        let flat = world(|_| None);
        assert_eq!(east(&flat), ([2_600, 5_000, 500], Heading::new(4)));
        let step = world(|y| (y == 5).then_some(SOLID));
        let mut at = [2_500, 5_000, 500];
        for _ in 0..8 {
            let h = Heading::new(4);
            at = steer(&step, at, h, h, STRIDE).expect("有路").0;
        }
        assert_eq!(at, [3_300, 6_000, 500]);
    }

    #[test]
    fn a_low_plate_is_stepped_onto_at_its_own_height_and_left_again() {
        let plate = world(|y| (y == 5).then_some(Cell::up_to(250)));
        let h = Heading::new(4);
        let mut at = [2_500, 5_000, 500];
        for _ in 0..8 {
            at = steer(&plate, at, h, h, STRIDE).expect("有路").0;
        }
        assert_eq!(at, [3_300, 5_250, 500]);
        // 台面上再高一格的方块照样能踏上去。
        let block = |p: [Coord; 3]| {
            Some(match p {
                [0..=2, 5, _] => Cell::up_to(250),
                [x, 5, _] if x > 2 => SOLID,
                [_, y, _] => Cell::whole(y < 5, false),
            })
        };
        let up = steer(&block, [2_950, 5_250, 500], h, h, STRIDE).expect("有路");
        assert_eq!(up.0, [3_050, 6_000, 500]);
    }

    #[test]
    fn walls_and_cliffs_are_walked_around() {
        for edit in [
            (|y| (y == 5 || y == 6).then_some(SOLID)) as fn(Coord) -> Option<Cell>,
            |y| (y < 5).then_some(AIR),
        ] {
            let (at, heading) = east(&world(edit));
            assert_ne!(heading, Heading::new(4));
            assert!(at[0] < 2_700, "不往墙里和坑里走：{at:?}");
        }
    }

    #[test]
    fn nowhere_to_go_is_reported() {
        let pillar = |p: [Coord; 3]| Some(if p == [0, 4, 0] { SOLID } else { AIR });
        let h = Heading::new(0);
        let stride = Stride {
            length_mm: 400,
            ..STRIDE
        };
        assert_eq!(steer(&pillar, [500, 5_000, 500], h, h, stride), None);
    }

    #[test]
    fn diagonal_walk_never_pokes_side_into_adjacent_wall() {
        // 墙在 x >= 3 且 y = 5..=6；生物贴墙斜走东北（heading 2）时不得把右半身探进 x = 3。
        let wall = world(|y| (y == 5 || y == 6).then_some(SOLID));
        let ne = Heading::new(2);
        let (next, _) = steer(&wall, [2_650, 5_000, 500], ne, ne, STRIDE).expect("可沿墙绕行");
        assert!(
            next[0] + coord(STRIDE.half_width_mm) <= 3_000,
            "斜向贴墙不应把身体探入墙内：{next:?}"
        );
    }
}
