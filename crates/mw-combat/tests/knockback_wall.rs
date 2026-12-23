//! 击退防穿墙（预重叠、薄墙、埋入、角落、顶板、下落）与头部窒息盒的纯规则测试。

use mw_combat::{
    head_suffocates, melee_impulse, step_knockback_body, MOB_ATTACK_KNOCKBACK, MOB_EYE_Y_MM,
    MOB_HEAD_HALF_HEIGHT_MM, MOB_HEAD_HALF_WIDTH_MM,
};
use mw_coord::{coord, Coord};

const HW: i32 = 350;
const H: i32 = 1_800;

/// 地面 y < 5 实心，在 x = 4 竖一堵 1 格厚的薄墙（y = 5..=8）。
fn thin_wall_x4(p: [Coord; 3]) -> Option<i32> {
    let solid = p[1] < 5 || (p[0] == 4 && (5..=8).contains(&p[1]));
    Some(if solid { 1_000 } else { 0 })
}

/// 地面 y < 5 实心，在 z = -2 竖一堵 1 格厚的薄墙（y = 5..=8）。
fn thin_wall_zn2(p: [Coord; 3]) -> Option<i32> {
    let solid = p[1] < 5 || (p[2] == -2 && (5..=8).contains(&p[1]));
    Some(if solid { 1_000 } else { 0 })
}

#[test]
fn pre_overlapped_edge_against_thin_wall_never_clips_through_in_any_direction() {
    // 正向 +X：中心在 3800（空洞格 x=3），右边缘 4150 已预重叠薄墙 x=4。
    let (mut pos, mut vel) = ([3_800, 5_000, 500], [6_000, 2_770, 0]);
    for _ in 0..20 {
        let (p, v, _) = step_knockback_body(pos, vel, HW, H, 50, thin_wall_x4);
        (pos, vel) = (p, v);
        assert!(
            pos[0] + coord(HW) <= 4_000,
            "+X 预重叠墙边时穿进了薄墙: pos={pos:?}, vel={vel:?}"
        );
    }
    assert_eq!(pos[0], 3_650);
    assert_eq!(pos[1], 5_000);
    assert_eq!(vel, [0, 0, 0]);

    // 负向 -X：薄墙 x=4 在 [4000, 5000)，中心在 5200（空洞格 x=5），左边缘 4850 预重叠 x=4。
    let (mut pos, mut vel) = ([5_200, 5_000, 500], [-6_000, 2_770, 0]);
    for _ in 0..20 {
        let (p, v, _) = step_knockback_body(pos, vel, HW, H, 50, thin_wall_x4);
        (pos, vel) = (p, v);
        assert!(
            pos[0] - coord(HW) >= 5_000,
            "-X 预重叠墙边时穿进了薄墙: pos={pos:?}, vel={vel:?}"
        );
    }
    assert_eq!(pos[0], 5_350);
    assert_eq!(vel, [0, 0, 0]);

    // 负向 -Z：薄墙 z=-2 在 [-2000, -1000)，中心在 -800（空洞格 z=-1），边缘 -1150 预重叠 z=-2。
    let (mut pos, mut vel) = ([500, 5_000, -800], [0, 2_770, -6_000]);
    for _ in 0..20 {
        let (p, v, _) = step_knockback_body(pos, vel, HW, H, 50, thin_wall_zn2);
        (pos, vel) = (p, v);
        assert!(
            pos[2] - coord(HW) >= -1_000,
            "-Z 预重叠墙边时穿进了薄墙: pos={pos:?}, vel={vel:?}"
        );
    }
    assert_eq!(pos[2], -650);
    assert_eq!(vel, [0, 0, 0]);
}

#[test]
fn diagonal_corner_knockback_stops_flush_outside_both_walls() {
    let corner = |p: [Coord; 3]| {
        let solid = p[1] < 5 || ((p[0] >= 4 || p[2] >= 4) && (5..=8).contains(&p[1]));
        Some(if solid { 1_000 } else { 0 })
    };
    let (mut pos, mut vel) = ([3_500, 5_000, 3_500], [6_000, 2_770, 6_000]);
    for _ in 0..20 {
        let (p, v, _) = step_knockback_body(pos, vel, HW, H, 50, corner);
        (pos, vel) = (p, v);
        assert!(pos[0] + coord(HW) <= 4_000, "X 穿角: {pos:?}");
        assert!(pos[2] + coord(HW) <= 4_000, "Z 穿角: {pos:?}");
    }
    assert_eq!((pos[0], pos[2]), (3_650, 3_650));
}

#[test]
fn center_buried_mob_is_blocked_without_teleporting_out_or_falling_through() {
    // 整个 x = 4..=5, y = 5..=8 都是实心，生物中心已被埋在 (4500, 5000, 500)。
    let block = |p: [Coord; 3]| {
        let solid = p[1] < 5 || ((4..=5).contains(&p[0]) && (5..=8).contains(&p[1]));
        Some(if solid { 1_000 } else { 0 })
    };
    let (pos, vel, _) =
        step_knockback_body([4_500, 5_000, 500], [6_000, 2_770, 0], HW, H, 50, block);
    assert_eq!(pos[0], 4_500, "埋入实心格内不应向前推进也不应反向瞬移脱出");
    assert_eq!(
        pos[1], 5_000,
        "头顶卡在实心格内不应向上穿出也不应向下挤进地面"
    );
    assert_eq!(vel[0], 0);
    assert_eq!(vel[1], 0);

    // 脚心位于实心块内且速度向下时，不应向下穿透方块。
    let (pos_down, vel_down, _) =
        step_knockback_body([4_500, 5_200, 500], [0, -3_000, 0], HW, H, 50, block);
    assert_eq!(pos_down[1], 5_200);
    assert_eq!(vel_down[1], 0);
}

#[test]
fn ceiling_blocks_upward_knockback_in_two_block_corridor() {
    let corridor = |p: [Coord; 3]| Some(if p[1] < 5 || p[1] >= 7 { 1_000 } else { 0 });
    let (mut pos, mut vel) = ([500, 5_000, 500], [0, 6_000, 0]);
    for _ in 0..20 {
        let (p, v, _) = step_knockback_body(pos, vel, HW, H, 50, corridor);
        (pos, vel) = (p, v);
        assert!(pos[1] + coord(H) <= 7_000, "穿入顶板: {pos:?}");
    }
}

#[test]
fn mob_attack_knockback_profile_pushes_away_with_upward_lift() {
    let kb = melee_impulse(
        [1_000, 5_000, 0],
        [4_000, 5_000, 4_000],
        MOB_ATTACK_KNOCKBACK,
        false,
        0,
    );
    assert_eq!(kb, [3_000, 2_770, 4_000]);
}

#[test]
fn head_suffocates_matches_eye_aabb_and_leaves_wall_margin() {
    let wall_x4 = |c: [Coord; 3]| c[0] == 4 && c[1] == 6;
    // 紧贴墙面站立（x = 3650）：头部半宽 250 到 3899，留有 100 mm 安全余量，不窒息。
    assert!(!head_suffocates(
        [3_650, 5_000, 500],
        MOB_HEAD_HALF_WIDTH_MM,
        MOB_EYE_Y_MM,
        MOB_HEAD_HALF_HEIGHT_MM,
        wall_x4
    ));
    // 头部真正探入实心块（x = 3800，右界 4049 落入 x = 4）：触发窒息。
    assert!(head_suffocates(
        [3_800, 5_000, 500],
        MOB_HEAD_HALF_WIDTH_MM,
        MOB_EYE_Y_MM,
        MOB_HEAD_HALF_HEIGHT_MM,
        wall_x4
    ));
    // 两格高走廊顶板在 y = 7：眼高 6500 ± 100 只查 y = 6，不误判顶板窒息。
    let ceiling_y7 = |c: [Coord; 3]| c[1] >= 7;
    assert!(!head_suffocates(
        [500, 5_000, 500],
        MOB_HEAD_HALF_WIDTH_MM,
        MOB_EYE_Y_MM,
        MOB_HEAD_HALF_HEIGHT_MM,
        ceiling_y7
    ));
    // 透明/非不透明或未加载区块回调返回 false：不窒息。
    assert!(!head_suffocates(
        [4_500, 5_000, 500],
        MOB_HEAD_HALF_WIDTH_MM,
        MOB_EYE_Y_MM,
        MOB_HEAD_HALF_HEIGHT_MM,
        |_| false
    ));
}
