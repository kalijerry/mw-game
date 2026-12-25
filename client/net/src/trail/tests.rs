//! 确认、重走和装不下时怎么办。
use super::*;
use mw_network::authority::MotionMode;

fn at(x: f64) -> PlayerPose {
    PlayerPose {
        feet: [x, 64., 0.],
        ..Default::default()
    }
}

/// 每 20 毫秒往前走一格的四分之一，走 `n` 步。
fn walked(n: u32) -> (Trail, Instant) {
    let start = Instant::now();
    let mut trail = Trail::default();
    trail.clear();
    for i in 0..n {
        assert!(trail.record(
            at(f64::from(i) * 0.25),
            start + Duration::from_millis(20) * i
        ));
    }
    (trail, start + Duration::from_millis(20) * n)
}

fn sent(trail: &Trail) -> Vec<(u64, f64)> {
    let steps = trail.unconfirmed(0, false).steps;
    steps.iter().map(|s| (s.sequence, s.pose.feet[0])).collect()
}

#[test]
fn everything_unconfirmed_is_sent_again_until_the_server_settles_it() {
    let (mut trail, now) = walked(4);
    let now = Mark::Wall(now);
    assert_eq!(sent(&trail), [(1, 0.), (2, 0.25), (3, 0.5), (4, 0.75)]);
    assert_eq!(trail.hear((2, 0), at(0.25), now, true), None);
    assert_eq!(sent(&trail), [(3, 0.5), (4, 0.75)]);
    // 迟到的旧回复不会把确认点拉回去。
    assert_eq!(trail.hear((1, 0), at(0.), now, true), None);
    assert_eq!(sent(&trail), [(3, 0.5), (4, 0.75)]);
    assert_eq!(trail.hear((4, 0), at(0.75), now, true), None);
    assert_eq!(sent(&trail), [(4, 0.75)], "站着也要续租约");
    assert!(!trail.record_with_motion(at(0.75), None, now), "没动不记");
}

#[test]
fn a_correction_replays_what_was_walked_after_the_settled_step() {
    let (mut trail, now) = walked(4);
    let now = Mark::Wall(now);
    let told = trail.hear((2, 1), at(0.25), now, true).unwrap();
    assert_eq!(told.pose, at(0.25));
    assert_eq!(told.after, [[0.25, 0., 0.], [0.25, 0., 0.]]);
    // 重走时第二步撞上了墙。
    trail.retrace(&[[0.5, 64., 0.], [0.5, 64., 0.]]);
    assert_eq!(sent(&trail), [(5, 0.25), (6, 0.5), (7, 0.5)]);
    // 改之前发出的那些，回复里还是旧校正号，不再理会。
    assert_eq!(trail.hear((2, 0), at(0.25), now, true), None);
    assert_eq!(
        trail.hear((2, 1), at(0.25), now, true),
        None,
        "同一次只改一回"
    );
    // 马上又被改：不再重走。
    let told = trail.hear((5, 2), at(0.25), now, true).unwrap();
    assert!(told.after.is_empty());
    assert_eq!(sent(&trail), [(8, 0.25)]);
}

#[test]
fn a_teleport_stops_where_the_server_says() {
    let (mut trail, now) = walked(4);
    let now_mark = Mark::Wall(now);
    let told = trail.hear((2, 1), at(90.), now_mark, true).unwrap();
    assert_eq!((told.pose, told.after.len()), (at(90.), 0));
    // 已按入场换到新位置再走的，只换校正号，不打断。
    let (mut trail, now) = walked(4);
    let now_mark = Mark::Wall(now);
    trail.clear();
    trail.record(at(90.), now);
    trail.record(at(90.5), now + STEP);
    assert_eq!(trail.hear((2, 1), at(90.), now_mark, true), None);
    assert_eq!(sent(&trail), [(5, 90.), (6, 90.5)]);
    assert_eq!(trail.unconfirmed(0, false).turn, 1);
    // 等方块时听到的校正号也算数，不必再等一次回复。
    trail.clear();
    assert_eq!(trail.hear((6, 2), at(120.), now_mark, true), None);
    trail.record(at(120.), now);
    assert_eq!(trail.unconfirmed(0, false).turn, 2);
}

#[test]
fn move_meta_derives_mode_and_velocity() {
    let start = Instant::now();
    let mut trail = Trail::default();
    trail.clear();
    assert!(trail.record(at(0.0), start));
    let u1 = trail.unconfirmed(7, false);
    let stamp = FrameStamp::new("base:overworld", None, 1200, 3);
    let m1 = u1.move_meta(&stamp);
    assert_eq!(m1.stamp, stamp);
    assert_eq!(m1.motion.mode, MotionMode::Passive);
    assert_eq!(m1.motion.rel_vel, [0.0; 3]);

    assert!(trail.record(at(0.5), start + Duration::from_millis(100)));
    let u2 = trail.unconfirmed(7, false);
    let m2 = u2.move_meta(&stamp);
    assert_eq!(m2.motion.mode, MotionMode::Active);
    assert!((m2.motion.rel_vel[0] - 5.0).abs() < 1e-3);

    let explicit = MotionState {
        mode: MotionMode::FreeFloat,
        rel_vel: [1.0, 2.0, 3.0],
        constraint_active: false,
    };
    assert!(trail.record_with_motion(
        at(0.6),
        Some(explicit),
        Mark::Wall(start + Duration::from_millis(150))
    ));
    let u3 = trail.unconfirmed(7, false);
    assert_eq!(u3.move_meta(&stamp).motion, explicit);
}

#[test]
fn a_long_silence_keeps_the_corners() {
    let start = Instant::now();
    let mut trail = Trail::default();
    let corner = MAX_PATH_STEPS as u32;
    for i in 0..corner * 2 {
        let mut pose = at(f64::from(i.min(corner)) * 0.1);
        pose.feet[2] = f64::from(i.saturating_sub(corner)) * 0.1;
        trail.record(pose, start + Duration::from_millis(20) * i);
    }
    let steps = trail.unconfirmed(0, false).steps;
    assert_eq!(steps.len(), MAX_PATH_STEPS);
    assert!(steps.iter().any(|s| s.pose.feet == [15., 64., 0.]));
    assert_eq!(steps[0].pose, at(0.));
    let path = Unconfirmed {
        steps,
        ..Default::default()
    };
    path.path(3).seal().unwrap();
}

#[test]
fn virtual_clock_throttles_and_ages_by_game_ms() {
    let clock = VirtualClock::new(true);
    let mut trail = Trail::default();
    trail.set_clock(Some(Arc::clone(&clock)));
    trail.clear();
    assert!(trail.record_with_motion(at(0.0), None, clock.mark()));
    clock.advance_ms(10);
    assert!(
        !trail.record_with_motion(at(0.1), None, clock.mark()),
        "10ms 小于 STEP=15ms 应跳过"
    );
    clock.advance_ms(40);
    assert!(trail.record_with_motion(at(0.25), None, clock.mark()));
    let mut turned = at(0.25);
    turned.yaw = 0.5;
    clock.advance_ms(50);
    assert!(
        !trail.record_with_motion(turned, None, clock.mark()),
        "原地转头 50ms 小于 TURN=60ms 应跳过"
    );
    clock.advance_ms(10);
    assert!(trail.record_with_motion(turned, None, clock.mark()));
    clock.advance_ms(90);
    let path = trail.unconfirmed(1, false).path(7);
    let ages: Vec<u32> = path.steps.iter().map(|s| s.age_ms).collect();
    assert_eq!(ages, vec![200, 150, 90]);
    let stamp = FrameStamp::new("base:overworld", None, 200, 1);
    let meta = trail.unconfirmed(1, false).move_meta(&stamp);
    assert_eq!(meta.motion.mode, MotionMode::Passive);
}

#[test]
fn virtual_clock_again_window_uses_game_ms() {
    let clock = VirtualClock::new(true);
    let mut trail = Trail::default();
    trail.set_clock(Some(Arc::clone(&clock)));
    trail.clear();
    for i in 0..4 {
        assert!(trail.record_with_motion(at(f64::from(i) * 0.25), None, clock.mark()));
        clock.advance_ms(50);
    }
    let first = trail.hear((2, 1), at(0.25), clock.mark(), true).unwrap();
    assert_eq!(first.after.len(), 2);
    trail.retrace(&[[0.5, 64., 0.], [0.75, 64., 0.]]);
    clock.advance_ms(1400);
    let second = trail.hear((5, 2), at(0.25), clock.mark(), true).unwrap();
    assert!(second.after.is_empty(), "1400ms < AGAIN=1500ms 不应重走");
    clock.advance_ms(1500);
    assert!(trail.record_with_motion(at(0.5), None, clock.mark()));
    clock.advance_ms(50);
    assert!(trail.record_with_motion(at(0.75), None, clock.mark()));
    let third = trail.hear((8, 3), at(0.25), clock.mark(), true).unwrap();
    assert_eq!(third.after.len(), 2, "达到 1500ms 后应恢复重走");
}

#[test]
fn non_retrace_pull_snaps_to_server_pose_without_replaying_old_timestamps() {
    let (mut trail, now) = walked(4);
    let now_mark = Mark::Wall(now);
    let told = trail.hear((2, 1), at(0.25), now_mark, false).unwrap();
    assert_eq!(told.pose, at(0.25));
    assert!(told.after.is_empty(), "too_fast 首次拉回也不应重放旧步子");
    assert_eq!(sent(&trail), [(5, 0.25)]);
    trail.retrace(&[]);
    assert_eq!(sent(&trail), [(5, 0.25)]);
    assert!(trail.record(at(0.5), now + STEP));
    assert_eq!(sent(&trail), [(5, 0.25), (6, 0.5)]);
}
