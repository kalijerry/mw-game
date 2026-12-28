use super::*;
use mw_mainline::{WardenPhase, WardenState};

fn pose_at(x_mm: Coord, y_mm: Coord, z_mm: Coord) -> ActorPose {
    ActorPose {
        pos_mm: [x_mm, y_mm, z_mm],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}

#[test]
fn chase_moves_toward_target_and_stops_at_range() {
    let start = pose_at(0, 65_000, 0);
    let next = chase_pose(start, [10.0, 65.0, 0.0], 3_200, 2.6, 50, |_| true).unwrap();
    assert!(next.pos_mm[0] > start.pos_mm[0]);
    assert_eq!(next.pos_mm[2], 0);
    assert!(next.vel_mm_s[0] > 0);
    // 朝向和其他生物一致：0 面朝 +Z，走向 +X 是 90 度。
    assert_eq!(next.yaw_mdeg, 90_000);

    let diag = chase_pose(start, [-10.0, 65.0, 10.0], 2_800, 6.0, 50, |_| true).unwrap();
    assert!(diag.pos_mm[0] < 0);
    assert!(diag.pos_mm[2] > 0);

    let close = pose_at(500, 65_000, 500);
    let stopped = chase_pose(close, [1.5, 65.0, 0.5], 3_200, 2.6, 50, |_| true);
    if let Some(p) = stopped {
        assert_eq!(p.pos_mm, close.pos_mm);
        assert_eq!(p.vel_mm_s, [0; 3]);
    }
}

#[test]
fn chase_respects_void_island_boundary_and_slides() {
    // 已经面朝目标（+X）且迈不出去：没有任何变化。
    let edge = ActorPose {
        yaw_mdeg: 90_000,
        ..pose_at(VOID_SAFE_CHASE_RADIUS * 1_000 + 950, 65_000, 0)
    };
    let blocked = chase_pose(edge, [40.0, 65.0, 0.0], 2_800, 6.0, 50, in_void_safe_arena);
    assert!(blocked.is_none());

    let corner = pose_at(VOID_SAFE_CHASE_RADIUS * 1_000 - 1_000, 65_000, 0);
    let slid = chase_pose(
        corner,
        [35.0, 65.0, 10.0],
        3_400,
        6.0,
        50,
        in_void_safe_arena,
    )
    .unwrap();
    assert!(in_void_safe_arena([
        slid.pos_mm[0].div_euclid(1_000),
        65,
        slid.pos_mm[2].div_euclid(1_000),
    ]));
}

#[test]
fn knockback_is_nonzero_and_points_away() {
    let kb = compute_knockback_mm_s([0, 65_000, 0], [3.0, 65.0, 4.0], 5_000, 2_500);
    assert!(kb[0] > 0 && kb[2] > 0);
    assert_eq!(kb[1], 2_500);

    let neg = compute_knockback_mm_s([10_000, 65_000, 0], [6.0, 65.0, 0.0], 4_200, 2_400);
    assert_eq!(neg, [-4_200, 2_400, 0]);

    let overlap = compute_knockback_mm_s([5_000, 65_000, 5_000], [5.0, 65.0, 5.0], 4_200, 2_400);
    assert_ne!(overlap, [0; 3]);
    assert!(overlap[0] > 0);
}

#[test]
fn warden_phase2_and_shield_break_trigger_once() {
    let mut warden = WardenState::spawn(0);
    assert_eq!(warden.movement_speed_mm_s(), 2_800);
    for idx in 0..3 {
        let out = warden.destroy_crystal(idx);
        assert!(out.destroyed && !out.shield_broken && !out.entered_phase2);
    }
    let broken = warden.destroy_crystal(3);
    assert!(broken.shield_broken && broken.entered_phase2);
    assert_eq!(warden.phase, WardenPhase::Phase2);
    assert_eq!(warden.movement_speed_mm_s(), 3_400);

    // Repeat crystal break or hit must not re-fire shield_broken or entered_phase2.
    let again = warden.destroy_crystal(3);
    assert!(!again.destroyed && !again.shield_broken && !again.entered_phase2);
    let hit = warden.apply_hit(10);
    assert!(!hit.entered_phase2);
}

#[test]
fn a_warden_below_the_deck_or_past_the_rim_is_off_stage() {
    assert!(!off_stage([0, 65, 0]));
    assert!(!off_stage([14, 71, 0]), "在空中盘旋");
    assert!(off_stage([0, 64, 0]), "掉到台面里");
    assert!(off_stage([0, -200, 0]), "掉进虚空");
    assert!(off_stage([30, 65, 0]), "飘出场地");
}
