//! 底座主线敌怪与首领追击移动、边界安全判定与击退向量计算的纯函数。

use crate::authority::mainline::{block_name_at, is_creative};
use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_mainline::VOID_ARENA_CENTER;
use mw_runtime::ActorPose;
use mw_session::PlayerId;

/// 终境浮岛安全追击半径（相对竞技场中心保留 1 格余量，避免边缘滑出虚空）。
pub(super) const VOID_SAFE_CHASE_RADIUS: i64 = 23;
/// 单拍固定追击推进时长（毫秒），与权威 20 TPS 节奏一致。
pub(super) const CHASE_STEP_MS: i64 = 50;
/// 单次追击推进时长上限（毫秒）。
const MAX_CHASE_STEP_MS: i64 = 250;

/// 和平难度下的守卫不追击玩家，也不触发攻击冷却。
pub(super) fn hostile_targets(st: &AuthorityState) -> Vec<(PlayerId, [f64; 3])> {
    if st.srv_world.peaceful() {
        return Vec::new();
    }
    st.online_feet()
        .into_iter()
        .filter(|(id, _)| st.dims.current(*id).dim == st.cur_dim && !is_creative(st, *id))
        .collect()
}

/// 向当前维度的所有在线玩家发送一条主线战斗提示。
pub(in crate::authority::mainline) fn broadcast_dim_notice(st: &mut AuthorityState, msg: &str) {
    let recipients: Vec<PlayerId> = st
        .online_feet()
        .into_iter()
        .filter(|(id, _)| st.dims.current(*id).dim == st.cur_dim)
        .map(|(id, _)| id)
        .collect();
    for player in recipients {
        let _ = st.chat.tell(player, msg.to_owned());
    }
}

/// 判定目标脚底格是否空气、下方是否实心且满足终境浮岛安全半径。
pub(super) fn can_stand_at(st: &AuthorityState, cell: [Coord; 3], void_arena: bool) -> bool {
    if void_arena && !in_void_safe_arena(cell) {
        return false;
    }
    let below = [cell[0], cell[1].saturating_sub(1), cell[2]];
    let feet_ok = matches!(block_name_at(st, cell).as_deref(), Some("base:air"));
    let ground_ok = matches!(
        block_name_at(st, below).as_deref(),
        Some(name) if name != "base:air"
    );
    feet_ok && ground_ok
}

/// 首领脚下格连同四周一圈都能站，身子才不会插进旁边的方块。
pub(super) fn body_fits(st: &AuthorityState, [x, y, z]: [Coord; 3]) -> bool {
    (-1..=1).all(|dx: Coord| {
        (-1..=1).all(|dz: Coord| {
            can_stand_at(st, [x.saturating_add(dx), y, z.saturating_add(dz)], true)
        })
    })
}

/// 基于攻击者到目标的水平方向计算非零击退速度向量（毫米/秒）。
///
/// 若双方水平坐标完全重合，回退到确定性的 `+X` 方向推力，确保不会返回 `[0; 3]`。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn compute_knockback_mm_s(
    attacker_mm: [Coord; 3],
    target_feet: [f64; 3],
    horiz_mm_s: i32,
    up_mm_s: i32,
) -> [i32; 3] {
    let dx = target_feet[0] - attacker_mm[0] as f64 / 1_000.0;
    let dz = target_feet[2] - attacker_mm[2] as f64 / 1_000.0;
    let len = dx.hypot(dz);
    if len <= 1e-6 {
        return [horiz_mm_s.max(1), up_mm_s, 0];
    }
    let scale = f64::from(horiz_mm_s.max(1)) / len;
    let kx = (dx * scale).round() as i32;
    let kz = (dz * scale).round() as i32;
    if kx == 0 && kz == 0 && up_mm_s == 0 {
        [horiz_mm_s.max(1), 0, 0]
    } else {
        [kx, up_mm_s, kz]
    }
}

/// 判断格坐标是否位于终境浮岛安全圆盘半径内（使用 64 位 `Coord` 语义）。
pub(super) fn in_void_safe_arena(cell: [Coord; 3]) -> bool {
    let dx = i128::from(cell[0].saturating_sub(VOID_ARENA_CENTER[0]));
    let dz = i128::from(cell[2].saturating_sub(VOID_ARENA_CENTER[2]));
    let max_r = i128::from(VOID_SAFE_CHASE_RADIUS);
    dx * dx + dz * dz <= max_r * max_r
}

/// 计算朝目标水平追击一拍后的位姿；当 `can_stand` 拒绝移动时会尝试单轴滑动，仍不安全则原地转向。
pub(super) fn chase_pose(
    pose: ActorPose,
    target_feet: [f64; 3],
    speed_mm_s: i64,
    stop_range_m: f64,
    dt_ms: i64,
    can_stand: impl Fn([Coord; 3]) -> bool,
) -> Option<ActorPose> {
    if speed_mm_s <= 0 {
        return None;
    }
    let target_x = (target_feet[0] * 1_000.0).round() as Coord;
    let target_z = (target_feet[2] * 1_000.0).round() as Coord;
    let dx = target_x.saturating_sub(pose.pos_mm[0]);
    let dz = target_z.saturating_sub(pose.pos_mm[2]);
    let dist_mm = (dx as f64).hypot(dz as f64);
    if dist_mm <= 1.0 {
        return None;
    }
    let yaw_mdeg =
        ((dz as f64).atan2(dx as f64).to_degrees().rem_euclid(360.0) * 1_000.0).round() as i32;
    let stop_mm = (stop_range_m * 1_000.0).max(0.0);
    if dist_mm <= stop_mm {
        if pose.vel_mm_s == [0; 3] && pose.yaw_mdeg == yaw_mdeg {
            return None;
        }
        return Some(ActorPose {
            pos_mm: pose.pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg,
        });
    }
    let clamped_dt = dt_ms.clamp(1, MAX_CHASE_STEP_MS);
    let max_step_mm = (speed_mm_s.saturating_mul(clamped_dt)) / 1_000;
    let remain_mm = (dist_mm - stop_mm * 0.5).max(0.0);
    let step_mm = (max_step_mm as f64).min(remain_mm);
    let cand_x = pose.pos_mm[0].saturating_add((dx as f64 / dist_mm * step_mm).round() as Coord);
    let cand_z = pose.pos_mm[2].saturating_add((dz as f64 / dist_mm * step_mm).round() as Coord);
    let foot_y = pose.pos_mm[1].div_euclid(1_000);
    let to_cell =
        |x_mm: Coord, z_mm: Coord| [x_mm.div_euclid(1_000), foot_y, z_mm.div_euclid(1_000)];

    let chosen = if can_stand(to_cell(cand_x, cand_z)) {
        Some((cand_x, cand_z))
    } else if cand_x != pose.pos_mm[0] && can_stand(to_cell(cand_x, pose.pos_mm[2])) {
        Some((cand_x, pose.pos_mm[2]))
    } else if cand_z != pose.pos_mm[2] && can_stand(to_cell(pose.pos_mm[0], cand_z)) {
        Some((pose.pos_mm[0], cand_z))
    } else {
        None
    };

    match chosen {
        Some((nx, nz)) => {
            let vx = ((nx.saturating_sub(pose.pos_mm[0]) as i128 * 1_000) / i128::from(clamped_dt))
                as i32;
            let vz = ((nz.saturating_sub(pose.pos_mm[2]) as i128 * 1_000) / i128::from(clamped_dt))
                as i32;
            Some(ActorPose {
                pos_mm: [nx, pose.pos_mm[1], nz],
                vel_mm_s: [vx, 0, vz],
                yaw_mdeg,
            })
        }
        None => {
            if pose.vel_mm_s == [0; 3] && pose.yaw_mdeg == yaw_mdeg {
                None
            } else {
                Some(ActorPose {
                    pos_mm: pose.pos_mm,
                    vel_mm_s: [0; 3],
                    yaw_mdeg,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
        let edge = pose_at(VOID_SAFE_CHASE_RADIUS * 1_000 + 950, 65_000, 0);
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

        let overlap =
            compute_knockback_mm_s([5_000, 65_000, 5_000], [5.0, 65.0, 5.0], 4_200, 2_400);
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
}
