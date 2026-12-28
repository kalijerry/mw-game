use super::*;

#[test]
fn moves_follow_a_fixed_order() {
    assert_eq!(plan(0, true), Move::Circle);
    assert_eq!(plan(6_000, true), Move::Dive);
    assert_eq!(plan(7_500, true), Move::Climb);
    assert_eq!(plan(8_000, true), Move::Circle);
    assert_eq!(plan(0, false), Move::Land);
    assert_eq!(plan(2_000, false), Move::Grounded);
    assert_eq!(plan(9_000, false), Move::Takeoff);
    assert_eq!(plan(17_500, false), Move::Land);
}

#[test]
fn shielded_boss_never_lands() {
    assert!((0..16_000)
        .step_by(100)
        .all(|t| !matches!(plan(t, true), Move::Land | Move::Grounded)));
}

#[test]
fn steps_are_bounded_and_dives_stay_over_the_deck() {
    let start = ActorPose {
        pos_mm: [500, 65_000, 500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let next = toward(start, [0.5, 71.0, 0.5], CRUISE_MM_S, 100);
    assert_eq!(next.pos_mm, [500, 65_900, 500]);
    assert_eq!(next.vel_mm_s, [0, 9_000, 0]);
    // 朝向和其他生物一致：0 面朝 +Z，飞向 +X 是 90 度。
    assert_eq!(
        toward(start, [10.5, 65.0, 0.5], CRUISE_MM_S, 100).yaw_mdeg,
        90_000
    );
    let [x, y, z] = dive_point([200.0, 10.0, 0.5]);
    assert!((x - 21.5).abs() < 1e-9 && y == 65.0 && z == 0.5);
}
