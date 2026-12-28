use super::*;

fn sight(feet: [f64; 3], hurt: f32) -> SentinelSight {
    SentinelSight {
        id: 7,
        feet,
        yaw: 0.,
        hurt,
        light: [0, 255],
    }
}

fn run(tracker: &mut SentinelTracker, sights: &[SentinelSight], viewer: f64) -> Vec<SentinelDraw> {
    tracker.update(0.1, sights, [viewer, 0., 0.], [0; 6])
}

#[test]
fn walks_when_moving_and_swings_when_close() {
    let mut tracker = SentinelTracker::default();
    for i in 0..8 {
        let out = run(
            &mut tracker,
            &[sight([f64::from(i) * 0.3, 0., 0.], 0.)],
            40.,
        );
        if i == 7 {
            assert_eq!(out[0].pose.action, SentinelAction::Walk);
            assert!(out[0].stride > 0.);
        }
    }
    let out = run(&mut tracker, &[sight([2.1, 0., 0.], 0.)], 4.);
    assert_eq!(out[0].pose.action, SentinelAction::Attack);
}

#[test]
fn falls_only_if_it_vanishes_right_after_a_hit() {
    let mut tracker = SentinelTracker::default();
    run(&mut tracker, &[sight([0.; 3], 0.)], 40.);
    assert!(run(&mut tracker, &[], 40.).is_empty());
    run(&mut tracker, &[sight([0.; 3], 0.)], 40.);
    run(&mut tracker, &[sight([0.; 3], 1.)], 40.);
    assert_eq!(
        run(&mut tracker, &[], 40.)[0].pose.action,
        SentinelAction::Die
    );
}

#[test]
fn every_action_builds_a_closed_mesh() {
    for action in [
        SentinelAction::Idle,
        SentinelAction::Walk,
        SentinelAction::Attack,
        SentinelAction::Die,
    ] {
        let draw = SentinelDraw {
            feet: [0.5, 64., 0.5],
            yaw: 0.,
            pose: SentinelPose { action, time: 0.7 },
            stride: 1.,
            hurt: 0.,
            tiles: [0; 6],
            light: [0, 255],
        };
        let mesh = sentinel_mesh(&draw, 1);
        assert!(!mesh.opaque.vertices.is_empty());
        assert_eq!(
            mesh.opaque.indices.len() * 4,
            mesh.opaque.vertices.len() * 6
        );
    }
}
