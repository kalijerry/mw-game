//! `steer` 的测试。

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
