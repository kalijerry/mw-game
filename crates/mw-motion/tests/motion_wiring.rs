//! 跨模块联动：驱动换段、状态往返、嵌套姿态合成、边界夹紧与时间无关性。
use mw_motion::{
    Act, Drive, DriveError, DriveState, Pose, Quat, Rig, RigError, Seat, SpaceId, Time,
};
use std::f64::consts::TAU;

fn at(ms: i64) -> Time {
    Time::from_ms(ms)
}

fn seat(pos: [f64; 3], turn: Quat) -> Seat {
    Seat { at: pos, turn }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn pose_gap(a: Pose, b: Pose) -> f64 {
    let turn_d = (0..4).map(|i| (a.turn.0[i] - b.turn.0[i]).abs());
    let turn_max = turn_d.fold(0.0_f64, f64::max);
    dist(a.at, b.at)
        .max(dist(a.velocity, b.velocity))
        .max(dist(a.spin, b.spin))
        .max(turn_max)
}

fn mount(
    rig: &mut Rig,
    parent: Option<SpaceId>,
    pos: [f64; 3],
    turn: Quat,
    act: Act,
    d: Drive,
) -> SpaceId {
    rig.add(parent, seat(pos, turn), act, d).unwrap()
}

fn build_rig_with(drives: [Drive; 4]) -> (Rig, [SpaceId; 4]) {
    let mut rig = Rig::new();
    let tilt = Quat::about([1.0, 0.0, 0.0], 0.3);
    let c = mount(
        &mut rig,
        None,
        [10.0, 20.0, -5.0],
        Quat::IDENTITY,
        Act::Slide([3.0, 4.0, 0.0]),
        drives[0],
    );
    let t = mount(
        &mut rig,
        Some(c),
        [0.0, 8.0, 0.0],
        tilt,
        Act::Spin([0.0, 2.0, 0.0]),
        drives[1],
    );
    let a = mount(
        &mut rig,
        Some(t),
        [6.0, 0.0, 0.0],
        Quat::IDENTITY,
        Act::Slide([0.0, 0.0, 1.0]),
        drives[2],
    );
    let w = mount(
        &mut rig,
        Some(c),
        [-12.0, 0.0, 4.0],
        Quat::IDENTITY,
        Act::Spin([0.0, 0.0, 1.0]),
        drives[3],
    );
    (rig, [c, t, a, w])
}

fn build_rig() -> (Rig, [SpaceId; 4]) {
    build_rig_with([
        Drive::steady(0, 0.0, 2.0),
        Drive::steady(0, 0.0, 0.25),
        Drive::steady(0, 1.0, -0.5),
        Drive::steady(0, 0.5, -0.1),
    ])
}

#[test]
fn retarget_and_park_keep_nested_poses_continuous() {
    let (mut rig, [carrier, turret, arm, wheel]) = build_rig();
    let next_c = rig.drive(carrier).unwrap().retarget(2_000, -1.0, 1_500);
    let next_t = rig.drive(turret).unwrap().park(2_000, 4, 1_000, 0.2);
    let (before_t, before_a, before_w) = (
        rig.pose(turret, at(2_000)).unwrap(),
        rig.pose(arm, at(2_000)).unwrap(),
        rig.pose(wheel, at(2_000)).unwrap(),
    );
    assert!(rig.set_drive(carrier, next_c) && rig.set_drive(turret, next_t));
    assert!(pose_gap(before_t, rig.pose(turret, at(2_000)).unwrap()) < 1e-11);
    assert!(pose_gap(before_a, rig.pose(arm, at(2_000)).unwrap()) < 1e-11);
    assert!(pose_gap(before_w, rig.pose(wheel, at(2_000)).unwrap()) < 1e-11);

    let done = 2_000 + i64::from(next_t.state().over_ms);
    let parked = rig.drive(turret).unwrap();
    assert!(parked.settled(at(done)));
    let (place, rate) = parked.at(at(done + 500));
    assert_eq!((place * 4.0).fract(), 0.0);
    assert_eq!(rate, 0.0);
    assert!(dist(rig.pose(turret, at(done + 500)).unwrap().spin, [0.0; 3]) < 1e-12);
}

#[test]
fn drive_state_round_trip_reproduces_rig_poses() {
    let (mut src, s_ids) = build_rig();
    let c = src.drive(s_ids[0]).unwrap().retarget(500, 0.5, 800);
    let t = src.drive(s_ids[1]).unwrap().park(700, 8, 900, 0.15);
    assert!(src.set_drive(s_ids[0], c) && src.set_drive(s_ids[1], t));

    let restored = s_ids.map(|id| Drive::try_from(src.drive(id).unwrap().state()).unwrap());
    let (dst, d_ids) = build_rig_with(restored);
    for (s_id, d_id) in s_ids.into_iter().zip(d_ids) {
        for ms in [0, 500, 1_100, 2_500, 9_999] {
            let now = Time { ms, part: 0.25 };
            assert_eq!(src.pose(s_id, now), dst.pose(d_id, now));
        }
    }
}

#[test]
fn query_order_and_step_size_do_not_change_pose() {
    let (coarse, ids_a) = build_rig();
    let (fine, ids_b) = build_rig();
    for ms in (0..=6_000).step_by(2_000) {
        for id in ids_a {
            let _ = coarse.pose(id, at(ms));
        }
    }
    for ms in (0..=6_000).step_by(25).chain([4_500, 1_200, 3_000, 0]) {
        for id in ids_b {
            let _ = fine.pose(id, at(ms));
        }
    }
    for ms in [0, 2_000, 4_000, 6_000] {
        for (a, b) in ids_a.into_iter().zip(ids_b) {
            assert_eq!(coarse.pose(a, at(ms)), fine.pose(b, at(ms)));
        }
    }
}

#[test]
fn child_pose_matches_manual_parent_carry() {
    let (rig, [carrier, turret, arm, _]) = build_rig();
    let now = Time {
        ms: 3_456,
        part: 0.75,
    };
    let carrier_pose = rig.pose(carrier, now).unwrap();
    let (t_place, t_rate) = rig.drive(turret).unwrap().at(now);
    let tilt = Quat::about([1.0, 0.0, 0.0], 0.3);
    let expected_t = carrier_pose.carry(&Pose {
        at: [0.0, 8.0, 0.0],
        turn: tilt.then_inner(Quat::about([0.0, 1.0, 0.0], t_place.fract() * TAU)),
        velocity: [0.0; 3],
        spin: tilt.apply([0.0, t_rate * TAU, 0.0]),
    });
    assert!(pose_gap(expected_t, rig.pose(turret, now).unwrap()) < 1e-12);

    let (a_place, a_rate) = rig.drive(arm).unwrap().at(now);
    let expected_a = expected_t.carry(&Pose {
        at: [6.0, 0.0, a_place],
        turn: Quat::IDENTITY,
        velocity: [0.0, 0.0, a_rate],
        spin: [0.0; 3],
    });
    assert!(pose_gap(expected_a, rig.pose(arm, now).unwrap()) < 1e-12);
}

#[test]
fn zero_ramp_and_zero_divisions_are_clamped() {
    let d = Drive::steady(1_000, 0.3, -0.4);
    let retargeted = d.retarget(1_500, 0.8, 0);
    assert_eq!(retargeted.state().over_ms, 1);
    assert!(Drive::try_from(retargeted.state()).is_ok());

    let parked = d.park(1_500, 0, 0, 0.0);
    assert!(parked.state().over_ms >= 1);
    assert!(Drive::try_from(parked.state()).is_ok());
    let done = 1_500 + i64::from(parked.state().over_ms);
    let (place, rate) = parked.at(at(done));
    assert_eq!(place.fract(), 0.0, "分度夹紧为 1，应停在整数上");
    assert_eq!(rate, 0.0);
    assert!(parked.settled(at(done)));

    let mut rig = Rig::new();
    let id = mount(
        &mut rig,
        None,
        [0.0; 3],
        Quat::IDENTITY,
        Act::Spin([0.0, 1.0, 0.0]),
        parked,
    );
    let pose = rig.pose(id, at(done)).unwrap();
    assert!(pose.at.iter().chain(&pose.spin).all(|v| v.is_finite()));
}

#[test]
fn invalid_inputs_leave_rig_unchanged_and_ids_ordered() {
    let mut rig = Rig::new();
    let ok = Drive::resting(0.0);
    let id0 = mount(
        &mut rig,
        None,
        [0.0; 3],
        Quat([0.0, 0.0, 0.0, 2.0]),
        Act::Spin([0.0, 3.0, 0.0]),
        ok,
    );
    assert_eq!(id0.index(), 0);
    assert_eq!(
        rig.add(
            None,
            seat([0.0; 3], Quat([0.0; 4])),
            Act::Spin([0.0, 1.0, 0.0]),
            ok
        ),
        Err(RigError::BadShape)
    );
    assert_eq!(
        rig.add(
            None,
            seat([0.0; 3], Quat::IDENTITY),
            Act::Slide([0.0; 3]),
            ok
        ),
        Err(RigError::BadShape)
    );
    let id1 = mount(
        &mut rig,
        Some(id0),
        [1.0, 0.0, 0.0],
        Quat::IDENTITY,
        Act::Slide([1.0, 0.0, 0.0]),
        ok,
    );
    assert_eq!(id1.index(), 1);
    assert!(rig.pose(id0, at(0)).is_some());

    let (_, [_, _, _, foreign]) = build_rig();
    assert!(rig.drive(foreign).is_none() && !rig.set_drive(foreign, ok));
    assert!(!RigError::NoParent.to_string().is_empty());
    assert!(!RigError::BadShape.to_string().is_empty());

    let g = ok.state();
    for bad in [
        DriveState {
            from: f64::INFINITY,
            ..g
        },
        DriveState {
            rate: f64::NEG_INFINITY,
            ..g
        },
        DriveState {
            target: f64::NAN,
            ..g
        },
        DriveState {
            to: f64::INFINITY,
            ..g
        },
    ] {
        assert_eq!(Drive::try_from(bad), Err(DriveError::NotFinite));
    }
    assert!(!DriveError::NotFinite.to_string().is_empty());
    assert!(!DriveError::NoRamp.to_string().is_empty());
}

#[test]
fn extreme_timestamps_saturate_without_panic() {
    let mut rig = Rig::new();
    let d = Drive::steady(0, 0.0, 0.25);
    let id = mount(
        &mut rig,
        None,
        [0.0; 3],
        Quat::IDENTITY,
        Act::Spin([0.0, 0.0, 1.0]),
        d,
    );
    let early = rig.pose(id, at(i64::MIN)).unwrap();
    let late = rig.pose(id, at(i64::MAX)).unwrap();
    assert_eq!(early.turn, Quat::IDENTITY);
    assert!(late.at.iter().chain(&late.spin).all(|v| v.is_finite()));
    assert_eq!(Time::from_ms(i64::MIN).since(i64::MAX), i64::MIN as f64);
}
