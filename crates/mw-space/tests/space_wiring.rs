//! 跨模块联动：选空间、空间换算、环面格子接缝、视角扶正与确定性。
use mw_motion::{Pose, Quat};
use mw_ring::RingShape;
use mw_space::{choose, Candidate, Grid, Hold, Look, Mover, Placed, Settle, View};

const RING_HOLD: Hold = Hold::Field {
    enter: 12.0,
    leave: 16.0,
};
const CRAFT_HOLD: Hold = Hold::Touch { leave: 3.0 };
const PITCH_LIMIT: f64 = 1.55;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum SpaceKey {
    Ring,
    Craft,
    Rotor,
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn angle(a: Quat, b: Quat) -> f64 {
    let w = a.inverse().then_inner(b).0[3].abs().min(1.0);
    2.0 * w.acos()
}

fn cand(
    id: SpaceKey,
    distance: f64,
    hold: Hold,
    priority: i32,
    touched: bool,
) -> Candidate<SpaceKey> {
    Candidate {
        id,
        distance,
        hold,
        priority,
        touched,
    }
}

fn ring_placed() -> Placed {
    Placed {
        grid: Grid::Ring(RingShape::standard()),
        pose: Pose {
            at: [180.0, 96.0, -72.0],
            turn: Quat::about([0.6, 0.0, 0.8], 0.55),
            velocity: [2.5, -0.75, 1.25],
            spin: [0.01, 0.03, -0.02],
        },
    }
}

fn craft_placed() -> Placed {
    Placed {
        grid: Grid::Straight,
        pose: Pose {
            at: [192.0, 108.0, -64.0],
            turn: Quat::about([0.0, 0.6, 0.8], -0.4),
            velocity: [5.0, 0.5, -2.0],
            spin: [0.0, 0.04, 0.01],
        },
    }
}

fn space_for(key: Option<SpaceKey>, ring: &Placed, craft: &Placed) -> Option<Placed> {
    match key {
        Some(SpaceKey::Ring) => Some(*ring),
        Some(SpaceKey::Craft) => Some(*craft),
        Some(SpaceKey::Rotor) | None => None,
    }
}

fn ground_for(key: Option<SpaceKey>, ring: &Placed, craft: &Placed, at: [f64; 3]) -> Quat {
    match key {
        Some(SpaceKey::Ring) => ring.turn_at(at),
        Some(SpaceKey::Craft) => craft.turn_at(at),
        Some(SpaceKey::Rotor) | None => Quat::IDENTITY,
    }
}

fn to_outer(space: Option<&Placed>, mover: Mover) -> Mover {
    match space {
        Some(s) => s.leave(mover),
        None => mover,
    }
}

#[test]
fn choose_handoff_chain_conserves_world_position_velocity_and_view() {
    let ring = ring_placed();
    let craft = craft_placed();
    let start_outer = Mover {
        at: ring.point_out([42.0, 1.5, 9.0]),
        velocity: [3.2, 0.4, -1.8],
    };
    let start_cam = Look {
        yaw: 0.7,
        pitch: -0.35,
    }
    .turn();

    type Step<'a> = (bool, &'a [Candidate<SpaceKey>], Option<SpaceKey>);
    let steps: [Step<'_>; 5] = [
        // 1. 外层进入大环重力场
        (
            false,
            &[cand(SpaceKey::Ring, 8.0, RING_HOLD, 1, false)],
            Some(SpaceKey::Ring),
        ),
        // 2. 落到大环上的载具：脚接触载具后切到载具
        (
            false,
            &[
                cand(SpaceKey::Ring, 1.0, RING_HOLD, 1, false),
                cand(SpaceKey::Craft, 0.0, CRAFT_HOLD, 0, true),
            ],
            Some(SpaceKey::Craft),
        ),
        // 3. 在载具上站稳时，头顶扫过更高优先级的范围也不被抢走
        (
            true,
            &[
                cand(SpaceKey::Craft, 0.0, CRAFT_HOLD, 0, false),
                cand(SpaceKey::Ring, 0.5, RING_HOLD, 9, true),
            ],
            Some(SpaceKey::Craft),
        ),
        // 4. 跳离载具后回到仍在范围内的大环
        (
            false,
            &[
                cand(SpaceKey::Craft, 4.5, CRAFT_HOLD, 0, false),
                cand(SpaceKey::Ring, 4.0, RING_HOLD, 1, false),
            ],
            Some(SpaceKey::Ring),
        ),
        // 5. 离开大环范围回到外层
        (
            false,
            &[cand(SpaceKey::Ring, 17.0, RING_HOLD, 1, false)],
            None,
        ),
    ];

    let mut current = None;
    let mut mover = start_outer;
    let mut view = View::reframe(start_cam, Quat::IDENTITY, PITCH_LIMIT);

    for (grounded, cands, expected) in steps {
        let next = choose(current, grounded, cands);
        assert_eq!(next, expected);
        let from_space = space_for(current, &ring, &craft);
        let to_space = space_for(next, &ring, &craft);
        let old_ground = ground_for(current, &ring, &craft, mover.at);
        let cam_before = view.camera(old_ground);
        let outer = to_outer(from_space.as_ref(), mover);
        let next_mover = match to_space {
            Some(space) => space.enter(outer),
            None => outer,
        };
        let back = to_outer(to_space.as_ref(), next_mover);
        assert!(gap(outer.at, back.at) < 1e-7, "位置换算发生跳变");
        assert!(
            gap(outer.velocity, back.velocity) < 1e-7,
            "速度换算发生跳变"
        );

        let new_ground = ground_for(next, &ring, &craft, next_mover.at);
        view = View::reframe(cam_before, new_ground, PITCH_LIMIT);
        assert!(angle(view.camera(new_ground), cam_before) < 1e-6);

        current = next;
        mover = next_mover;
    }

    assert_eq!(current, None);
    assert!(gap(mover.at, start_outer.at) < 1e-6);
    assert!(gap(mover.velocity, start_outer.velocity) < 1e-6);
}

#[test]
fn choose_rejects_invalid_locks_and_is_permutation_deterministic() {
    let rotor = cand(SpaceKey::Rotor, 0.0, Hold::Never, 99, true);
    let ring = cand(SpaceKey::Ring, 5.0, RING_HOLD, 2, false);
    let craft = cand(SpaceKey::Craft, 5.0, RING_HOLD, 2, false);

    // 原空间消失或为 Never 时，即使 grounded=true 也不能继续锁定。
    assert_eq!(choose(Some(SpaceKey::Craft), true, &[rotor]), None);
    assert_eq!(choose(Some(SpaceKey::Rotor), true, &[rotor]), None);
    assert_eq!(
        choose(Some(SpaceKey::Rotor), true, &[rotor, ring]),
        Some(SpaceKey::Ring)
    );

    // 同优先级、同距离时，无论候选顺序如何都选编号更小者（Ring < Craft）。
    let perms: [[Candidate<SpaceKey>; 3]; 6] = [
        [rotor, ring, craft],
        [rotor, craft, ring],
        [ring, rotor, craft],
        [ring, craft, rotor],
        [craft, rotor, ring],
        [craft, ring, rotor],
    ];
    for p in perms {
        assert_eq!(choose(None, false, &p), Some(SpaceKey::Ring));
    }
}

#[test]
fn ring_grid_unwind_near_and_sight_stay_continuous_across_seam() {
    let shape = RingShape::standard();
    let grid = Grid::Ring(shape);
    let placed = ring_placed();
    let along = f64::from(shape.along());
    let around = f64::from(shape.around());

    // 跨过接缝的等价点经过 unwind / near 后空间位置一致，且 near 选最近代表。
    let base = [2.0, 1.75, 1.5];
    let wrapped = [base[0] + along, base[1], base[2] + around * 2.0];
    let unwound = grid.unwind(wrapped);
    assert!(gap(unwound, base) < 1e-9);
    assert!(gap(placed.point_out(wrapped), placed.point_out(unwound)) < 1e-7);

    let orig = [along - 1.5, 1.75, around - 0.5];
    let near_seam = grid.near(orig, [1.0, 1.75, 0.5]);
    assert!(near_seam[0] < 0.0 && near_seam[2] < 0.0);
    assert!(gap(grid.bend(near_seam), grid.bend(orig)) < 1e-8);

    // 直格子的 unwind 与 near 原样返回。
    assert_eq!(Grid::Straight.unwind(wrapped), wrapped);
    assert_eq!(Grid::Straight.near(wrapped, base), wrapped);

    // sight 从接缝内侧朝接缝外直线推进时，返回连续坐标并与空间直线终点一致。
    let from = [along - 0.75, 2.0, around - 0.25];
    let hit = grid.sight(from, [1.0, 0.0, 0.0], 2.0);
    assert!(hit[0] > along, "sight 不应跳回 0 附近");
    let axes = grid.axes(from);
    let start = grid.bend(from);
    let expected_space = [0, 1, 2].map(|i| start[i] + axes[0][i] * 2.0);
    assert!(gap(grid.bend(hit), expected_space) < 1e-7);
}

#[test]
fn settle_clamps_negative_dt_and_converges_deterministically() {
    let mut done = Settle::DONE;
    done.advance(1.0);
    done.advance(-0.5);
    assert!(done.done());
    assert_eq!(done.turn(), Quat::IDENTITY);

    let camera = Look {
        yaw: 1.1,
        pitch: 1.9,
    }
    .turn();
    let ground = ring_placed().turn_at([10.0, 0.0, 3.0]);
    let mut a = View::reframe(camera, ground, PITCH_LIMIT);
    let mut b = a;
    assert!(!a.settle.done());

    a.settle.advance(-1.0);
    assert_eq!(a, b, "负时间步不能倒退或改变扶正状态");

    for _ in 0..120 {
        a.settle.advance(1.0 / 60.0);
    }
    b.settle.advance(2.0);
    assert!(a.settle.done() && b.settle.done());
    assert_eq!(a.settle.turn(), Quat::IDENTITY);
    assert_eq!(b.settle.turn(), Quat::IDENTITY);
    assert_eq!(a.camera(ground), b.camera(ground));
}
