//! 跨模块接线集成测试：串联朝向、转向、重力、浮泳、闲逛与畜群感知，核对状态切换、边界、确定性与远端 64 位坐标。

use mw_behavior::{
    fall, float, graze, heading_of, sense, standable_feet, standable_mm, steer, wander, wet, Cell,
    Heading, Scare, Senses, Stride, Wanderer, GRAVITY_MM_S2, TERMINAL_FALL_MM_S,
};
use mw_coord::{Coord, HORIZONTAL_LIMIT};

const SOLID: Cell = Cell::whole(true, false);
const WATER: Cell = Cell::whole(false, true);
const AIR: Cell = Cell::whole(false, false);

const ANIMAL: Wanderer = Wanderer {
    seed: 19,
    id: 7,
    speed_mm_s: 1_000,
    half_width_mm: 350,
};

const STRIDE: Stride = Stride {
    half_width_mm: 350,
    length_mm: 100,
    drop: 1,
};

fn far_cell() -> Coord {
    Coord::try_from(HORIZONTAL_LIMIT - 64).expect("64 位坐标可容纳边缘格")
}

fn pond_world(base_cell: Coord) -> impl Fn([Coord; 3]) -> Option<Cell> {
    move |[x, y, _]| {
        let rx = x - base_cell;
        let solid = y < 2 || (rx >= 6 && y < 5);
        Some(Cell::whole(solid, !solid && (1..=5).contains(&rx) && y < 5))
    }
}

#[test]
fn swim_overrides_scare_and_lure_until_back_on_shore() {
    let world = pond_world(0);
    let senses = Senses {
        scare: Some([9_500, 5_000, 500]),
        scare_until_ms: 60_000,
        lure: Some([12_000, 5_000, 500]),
    };
    let (mut at, mut yaw, mut vy) = ([3_500, 7_000, 500], 0, 0);
    let mut saw_wet = false;
    let mut climbed_out = false;
    for step in 1..=260 {
        let now = step * 50;
        (at, vy) = float(&world, at, vy, 50, 600);
        if wet(&world, at) {
            saw_wet = true;
            assert_eq!(vy, 0, "入水后竖直速度归零");
        }
        (at, yaw) = graze(ANIMAL, senses, now, 50, at, yaw, &world);
        if saw_wet && !wet(&world, at) && at[0] >= 6_000 {
            climbed_out = true;
            break;
        }
    }
    assert!(saw_wet, "应当掉入水池");
    assert!(climbed_out, "惊吓与饲料存在时仍应先游回岸上：{at:?}");
    assert_eq!(at[1], 5_000);
}

#[test]
fn float_clamps_draft_and_handles_zero_dt() {
    let sea = |[_, y, _]: [Coord; 3]| Some(Cell::whole(y < 2, (2..5).contains(&y)));
    assert!(!wet(&sea, [500, 6_000, 500]));
    assert!(wet(&sea, [500, 5_000, 500]));
    assert!(wet(&sea, [500, 4_500, 500]));

    let (mut shallow, mut deep) = ([500, 4_500, 500], [500, 4_500, 500]);
    for _ in 0..40 {
        (shallow, _) = float(&sea, shallow, 0, 50, -500);
        (deep, _) = float(&sea, deep, 0, 50, 9_000);
    }
    assert_eq!(shallow[1], 4_999, "吃水下限钳制到 1 毫米");
    assert_eq!(deep[1], 4_000, "吃水上限钳制到 1000 毫米");
    assert_eq!(
        fall(&sea, [500, 8_000, 500], -2_000, 0),
        ([500, 8_000, 500], -2_000)
    );
}

#[test]
fn fall_terminal_velocity_and_unloaded_hold() {
    let deep = |[_, y, _]: [Coord; 3]| Some(if y < -1_000 { SOLID } else { AIR });
    let (mut at, mut vy) = ([500, 500_000, 500], 0);
    for _ in 0..200 {
        (at, vy) = fall(&deep, at, vy, 50);
    }
    assert_eq!(i64::from(vy), -TERMINAL_FALL_MM_S);

    let (mut single, mut v1) = ([500, 100_000, 500], 0);
    (single, v1) = fall(&deep, single, v1, 100);
    let (mut split, mut v2) = ([500, 100_000, 500], 0);
    (split, v2) = fall(&deep, split, v2, 50);
    (split, v2) = fall(&deep, split, v2, 50);
    assert_eq!((single, v1), (split, v2));
    assert_eq!(i64::from(v1), -GRAVITY_MM_S2 / 10);

    let unloaded = |_: [Coord; 3]| None;
    assert_eq!(standable_feet(&unloaded, 0, 0, 5, 3), None);
    assert_eq!(standable_mm(&unloaded, 0, 0, 5, 3), None);
    assert!(!wet(&unloaded, [0, 5_000, 0]));
    assert_eq!(
        fall(&unloaded, [0, 5_000, 0], -4_000, 50),
        ([0, 5_000, 0], 0)
    );
    assert_eq!(
        steer(
            &unloaded,
            [0, 5_000, 0],
            Heading::new(0),
            Heading::new(0),
            STRIDE
        ),
        None
    );
    assert_eq!(
        wander(ANIMAL, 1_000, 50, [0, 5_000, 0], 0, &unloaded),
        ([0, 5_000, 0], 0)
    );
}

#[test]
fn sense_boundaries_latest_scare_and_saturation() {
    let feet = [10_000, 5_000, 10_000];
    let old = Scare::new([11_000, 5_000, 10_000], 1_000);
    let newer = Scare::new([9_000, 5_000, 10_000], 2_000);
    let expired = Scare::new([10_500, 5_000, 10_000], 0);
    let too_high = Scare::new([10_000, 9_001, 10_000], 2_500);
    let edge_height = Scare::new([10_000, 9_000, 10_000], 2_500);

    assert!(!old.over(3_999));
    assert!(old.over(4_000));

    let s = sense(feet, 3_500, &[old, newer, expired, too_high], &[]);
    assert_eq!(s.scare, Some([9_000, 5_000, 10_000]));

    let at_edge = sense(feet, 3_500, &[edge_height], &[]);
    assert_eq!(at_edge.scare, Some([10_000, 9_000, 10_000]));

    let lured = sense(
        feet,
        3_500,
        &[],
        &[[10_000, 9_001, 10_000], [10_000, 9_000, 10_000]],
    );
    assert_eq!(lured.lure, Some([10_000, 9_000, 10_000]));

    // 已有惊吓时 shy 不覆盖惊吓；u64::MAX 下不溢出。
    let kept = s.shy(feet, &[[10_500, 5_000, 10_000]], 5_000, u64::MAX);
    assert_eq!(kept.scare, s.scare);
    let max_scare = Scare::new(feet, u64::MAX);
    assert!(!max_scare.over(u64::MAX - 1));
    assert!(max_scare.over(u64::MAX));
    let shy_max = Senses::default().shy(feet, &[feet], 2_000, u64::MAX);
    assert_eq!(shy_max.scare_until_ms, u64::MAX);
}

#[test]
fn graze_overlap_and_priority_rules() {
    let flat = |[_, y, _]: [Coord; 3]| Some(if y < 5 { SOLID } else { AIR });
    let feet = [5_500, 5_000, 5_500];

    let overlap_lure = Senses {
        lure: Some(feet),
        ..Senses::default()
    };
    assert_eq!(
        graze(ANIMAL, overlap_lure, 1_000, 50, feet, 45_000, &flat),
        (feet, 45_000)
    );

    let overlap_scare = Senses {
        scare: Some(feet),
        scare_until_ms: 10_000,
        lure: Some([20_000, 5_000, 5_500]),
    };
    let (next_a, yaw_a) = graze(ANIMAL, overlap_scare, 1_000, 50, feet, 0, &flat);
    let other = Wanderer {
        id: ANIMAL.id + 1,
        ..ANIMAL
    };
    let (next_b, yaw_b) = graze(other, overlap_scare, 1_000, 50, feet, 0, &flat);
    assert_ne!(next_a, feet, "重叠惊吓源仍应逃开");
    assert_ne!((next_a, yaw_a), (next_b, yaw_b), "不同编号按 id 选逃跑方向");
}

#[test]
fn cell_blocks_heading_wrap_and_airborne_step_limit() {
    assert!(!Cell::up_to(0).solid);
    assert_eq!(Cell::up_to(0).blocks_mm(), 0);
    assert_eq!(Cell::up_to(375).blocks_mm(), 375);
    assert_eq!(WATER.blocks_mm(), 1_000);
    assert_eq!(Cell::whole(true, true).blocks_mm(), 1_000);

    assert_eq!(heading_of(0, 0), None);
    for a in 0..16 {
        for b in 0..16 {
            let d = Heading::new(a).delta(Heading::new(b));
            assert!((-8..=7).contains(&d));
            assert_eq!(Heading::new(a).turned(d), Heading::new(b));
        }
    }

    // 悬空且不在台面上时不能往上攀一格。
    let ledge = |[x, y, _]: [Coord; 3]| {
        Some(if y < 5 || (x >= 3 && y == 5) {
            SOLID
        } else {
            AIR
        })
    };
    let east = Heading::new(4);
    let (next, dir) = steer(&ledge, [2_950, 5_400, 500], east, east, STRIDE).expect("可避开台阶");
    assert_ne!(dir, east);
    assert!(
        next[0] < 3_000 && next[1] == 5_400,
        "悬空不得攀上高台：{next:?}"
    );

    // 半砖上方净空不足时不可踏入。
    let low_slab = |[x, y, _]: [Coord; 3]| {
        Some(match (x, y) {
            (x, 5) if x >= 3 => Cell::up_to(250),
            (x, 7) if x >= 3 => SOLID,
            (_, y) if y < 5 => SOLID,
            _ => AIR,
        })
    };
    assert_eq!(
        steer(&low_slab, [2_800, 5_000, 500], east, east, STRIDE),
        None
    );
}

#[test]
fn far_coord_behavior_matches_origin_and_is_deterministic() {
    let run = |base_cell: Coord| {
        let base_mm = base_cell * 1_000;
        let world = pond_world(base_cell);
        let person = [base_mm + 8_500, 5_000, base_mm + 500];
        let (mut at, mut yaw, mut vy) = ([base_mm + 4_500, 6_500, base_mm + 500], 0, 0);
        let mut trace = Vec::new();
        for step in 1..=160 {
            let now = step * 50;
            (at, vy) = float(&world, at, vy, 50, 600);
            let senses = Senses::default().shy(at, &[person], 6_000, now);
            (at, yaw) = graze(ANIMAL, senses, now, 50, at, yaw, &world);
            trace.push(([at[0] - base_mm, at[1], at[2] - base_mm], yaw, vy));
        }
        trace
    };

    let near = run(0);
    assert_eq!(near, run(0), "重复运行轨迹应完全一致");
    let edge = far_cell();
    for at in [edge, -edge] {
        assert_eq!(run(at), near, "远端坐标 {at} 行为应与原点一致");
    }
}

#[test]
fn wander_seed_and_id_change_path_while_steer_prefers_facing_side() {
    let flat = |[_, y, _]: [Coord; 3]| Some(if y < 5 { SOLID } else { AIR });
    let run = |w: Wanderer| {
        let (mut at, mut yaw) = ([5_000, 5_000, 5_000], 0);
        let mut out = Vec::new();
        for step in 1..=200 {
            (at, yaw) = wander(w, step * 50, 50, at, yaw, &flat);
            out.push((at, yaw));
        }
        out
    };
    let base = run(ANIMAL);
    assert_eq!(base, run(ANIMAL));
    assert_ne!(base, run(Wanderer { seed: 20, ..ANIMAL }));
    assert_ne!(base, run(Wanderer { id: 8, ..ANIMAL }));

    // 前方有墙时，先试靠近当前朝向 facing 的一侧。
    let wall = |[x, y, _]: [Coord; 3]| {
        Some(if y < 5 || (x >= 3 && (5..=6).contains(&y)) {
            SOLID
        } else {
            AIR
        })
    };
    let east = Heading::new(4);
    let (_, turned_south) =
        steer(&wall, [2_500, 5_000, 500], east.turned(-1), east, STRIDE).expect("可绕行");
    let (_, turned_north) =
        steer(&wall, [2_500, 5_000, 500], east.turned(1), east, STRIDE).expect("可绕行");
    assert_eq!(turned_south, east.turned(-2));
    assert_eq!(turned_north, east.turned(2));
}
