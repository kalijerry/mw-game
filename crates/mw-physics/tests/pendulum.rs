//! 绳索解析对照和约束不变量。

use mw_motion::Pose;
use mw_physics::pendulum::{space_anchor, step, RopeInput, DRIVE_ACCEL, MIN_LENGTH, REEL_SPEED};
use mw_physics::{InertialState, FIXED_DT as DT};
use mw_space::{Grid, Placed};

const ZERO: [f64; 3] = [0.0; 3];
const ANCHOR: InertialState = InertialState {
    pos: ZERO,
    vel: ZERO,
};
const GRAVITY: [f64; 3] = [0.0, -20.0, 0.0];

fn norm2(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum()
}

fn swing(angle: f64, radius: f64) -> InertialState {
    InertialState {
        pos: [radius * angle.sin(), -radius * angle.cos(), 0.0],
        vel: ZERO,
    }
}

#[test]
fn small_angle_period_and_no_secular_energy_drift() {
    let radius = 5.0;
    let expected = std::f64::consts::TAU * (radius / -GRAVITY[1]).sqrt();
    let mut bob = swing(0.01, radius);
    let energy = |b: InertialState| 0.5 * norm2(b.vel) - GRAVITY[1] * (radius + b.pos[1]);
    let initial = energy(bob);
    let mut crossings = Vec::new();
    let mut error = 0_f64;
    for i in 0..48_000 {
        let result = step(bob, [ANCHOR; 2], radius, GRAVITY, RopeInput::default()).unwrap();
        assert!(result.taut);
        let next = result.body;
        if bob.pos[0] > 0.0 && next.pos[0] <= 0.0 {
            let phase = bob.pos[0] / (bob.pos[0] - next.pos[0]);
            crossings.push((f64::from(i) + phase) * DT);
        }
        error = error.max((energy(next) / initial - 1.0).abs());
        assert!((norm2(next.pos) - radius * radius).abs() < 1e-11);
        bob = next;
    }
    assert!(crossings.len() >= 127);
    let period = (crossings.last().unwrap() - crossings[0]) / (crossings.len() - 1) as f64;
    println!("单摆 48000 步，周期 {period:.9} 秒，最大相对能量误差 {error:.9}");
    assert!(
        (period / expected - 1.0).abs() < 3e-5,
        "{period} / {expected}"
    );
    assert!(error < 8e-5, "{error}");
}

#[test]
fn inclined_plane_swing_preserves_angular_momentum_without_gravity() {
    let mut bob = swing(0.0, 1.5);
    bob.vel = [13.0, 0.0, -11.0];
    for _ in 0..12_000 {
        bob = step(bob, [ANCHOR; 2], 1.5, ZERO, RopeInput::default())
            .unwrap()
            .body;
        let [x, y, z] = bob.pos;
        let [vx, vy, vz] = bob.vel;
        assert!((y * vz - z * vy - 16.5).abs() < 1e-8);
        assert!((x * vy - y * vx - 19.5).abs() < 1e-8);
        assert!((norm2(bob.vel) - 290.0).abs() < 1e-8);
    }
}

#[test]
fn slack_free_fall_catches_once_and_never_pushes() {
    let mut bob = ANCHOR;
    let mut switches = 0;
    let mut taut = false;
    for i in 1..=240 {
        let result = step(bob, [ANCHOR; 2], 3.0, GRAVITY, RopeInput::default()).unwrap();
        bob = result.body;
        if result.taut != taut {
            switches += 1;
        }
        taut = result.taut;
        if taut {
            assert!((bob.pos[1] + 3.0).abs() < 1e-13);
            assert!(norm2(bob.vel) < 1e-25);
        } else {
            let t = f64::from(i) * DT;
            assert!((bob.pos[1] + 10.0 * t * t).abs() < 1e-12);
        }
    }
    assert_eq!(switches, 1);
    bob.vel = [0.0, 2.0, 0.0];
    let inward = step(bob, [ANCHOR; 2], 3.0, ZERO, RopeInput::default()).unwrap();
    assert!(!inward.taut);
    assert_eq!(inward.body.vel, bob.vel);
    let top = step(
        swing(std::f64::consts::PI, 3.0),
        [ANCHOR; 2],
        3.0,
        GRAVITY,
        RopeInput::default(),
    )
    .unwrap();
    assert!(!top.taut);
}

#[test]
fn controls_are_bounded_and_cannot_push_a_slack_body() {
    let mut input = RopeInput {
        drive: [1000.0, 4000.0, 0.0],
        ..RopeInput::default()
    };
    let bob = swing(0.0, 2.0);
    let driven = step(bob, [ANCHOR; 2], 2.0, ZERO, input).unwrap();
    assert!((norm2(driven.body.vel).sqrt() - DT * DRIVE_ACCEL).abs() < 1e-12);
    let slack = step(bob, [ANCHOR; 2], 3.0, ZERO, input).unwrap();
    assert_eq!(slack.body, bob);
    input.drive = ZERO;
    input.reel = 100.0;
    let payout = step(bob, [ANCHOR; 2], 2.0, ZERO, input).unwrap();
    assert!(!payout.taut);
    assert_eq!(payout.body, bob);
    assert_eq!(payout.length, 2.0 + DT * REEL_SPEED);
    input.reel = -100.0;
    let wind = step(bob, [ANCHOR; 2], 2.0, ZERO, input).unwrap();
    assert_eq!(wind.length, 2.0 - DT * REEL_SPEED);
    assert!((wind.body.vel[1] - REEL_SPEED).abs() < 1e-12);
    let min = step(swing(0.0, MIN_LENGTH), [ANCHOR; 2], MIN_LENGTH, ZERO, input).unwrap();
    assert_eq!(min.length, MIN_LENGTH);
    input.reel = f64::NAN;
    assert!(step(bob, [ANCHOR; 2], 2.0, ZERO, input).is_none());
}

#[test]
fn approaching_anchor_cannot_drag_a_body_after_the_rope_goes_slack() {
    let bob = swing(0.0, 2.0);
    let start = InertialState {
        pos: ZERO,
        vel: [0.0, -30.0, 0.0],
    };
    let end = InertialState {
        pos: [0.0, -30.0 * DT, 0.0],
        ..start
    };
    let input = RopeInput {
        damping: 3.0,
        ..RopeInput::default()
    };
    let result = step(bob, [start, end], 2.0, ZERO, input).unwrap();
    assert!(!result.taut);
    assert_eq!(result.body, bob);
}

#[test]
fn accelerating_anchor_only_pulls_when_the_rope_would_stretch() {
    let bob = swing(0.0, 2.0);
    for acceleration in [4.0, -4.0] {
        let end = InertialState {
            pos: [0.0, 0.5 * acceleration * DT * DT, 0.0],
            vel: [0.0, acceleration * DT, 0.0],
        };
        let result = step(bob, [ANCHOR, end], 2.0, ZERO, RopeInput::default()).unwrap();
        if acceleration > 0.0 {
            assert!(result.taut);
            assert_eq!(result.body.pos[1], end.pos[1] - 2.0);
            assert_eq!(result.body.vel, end.vel);
        } else {
            assert!(!result.taut);
            assert_eq!(result.body, bob);
        }
    }
}

#[test]
fn space_anchor_carries_spin_and_translation_once() {
    let platform = Placed {
        grid: Grid::Straight,
        pose: Pose {
            at: [8.0, 3.0, 0.0],
            velocity: [2.0, 0.0, 0.0],
            spin: [0.0, 0.0, 0.5],
            ..Pose::REST
        },
    };
    let anchor = space_anchor(&platform, [0.0, 2.0, 0.0]);
    assert_eq!(anchor.pos, [8.0, 5.0, 0.0]);
    assert_eq!(anchor.vel, [1.0, 0.0, 0.0]);
}
