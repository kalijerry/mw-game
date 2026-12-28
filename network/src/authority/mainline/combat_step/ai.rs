//! 底座主线敌怪与首领追击移动、边界安全判定与击退向量计算的纯函数。

use crate::authority::mainline::{block_name_at, is_creative};
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_mainline::{ENTITY_SANCTUM_WARDEN, VOID_ARENA_CENTER};
use mw_runtime::{ActorPose, Residency};
use mw_session::PlayerId;
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;

/// 终境浮岛安全追击半径（相对竞技场中心保留 1 格余量，避免边缘滑出虚空）。
pub(super) const VOID_SAFE_CHASE_RADIUS: i64 = 23;
/// 单拍固定追击推进时长（毫秒），与权威 20 TPS 节奏一致。
pub(super) const CHASE_STEP_MS: i64 = 50;
/// 单次追击推进时长上限（毫秒）。
const MAX_CHASE_STEP_MS: i64 = 250;

/// 和平难度下的守卫不追击玩家，也不触发攻击冷却。
pub(super) fn hostile_targets(st: &AuthorityState) -> Vec<(PlayerId, [f64; 3])> {
    if st.server.srv_world.peaceful() {
        return Vec::new();
    }
    st.online_feet()
        .into_iter()
        .filter(|(id, _)| {
            st.route.dims.current(*id).dim == st.route.cur_dim && !is_creative(st, *id)
        })
        .collect()
}

/// 向当前维度的所有在线玩家发送一条主线战斗提示。
pub(in crate::authority::mainline) fn broadcast_dim_notice(st: &mut AuthorityState, msg: &str) {
    let recipients: Vec<PlayerId> = st
        .online_feet()
        .into_iter()
        .filter(|(id, _)| st.route.dims.current(*id).dim == st.route.cur_dim)
        .map(|(id, _)| id)
        .collect();
    for player in recipients {
        let _ = st.online.chat.tell(player, msg.to_owned());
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

/// 让 `id` 原地停住。
pub(super) fn halt(st: &mut AuthorityState, id: u64, pose: &mut ActorPose) {
    if pose.vel_mm_s != [0; 3] {
        pose.vel_mm_s = [0; 3];
        st.wildlife.stride(id, *pose);
    }
}

/// 场地里有人、首领却不在活跃个体里（掉出去后连区块一起停放了）：在中心重新站起来。
/// 血量和护盾记在主线账本里，不受影响。
pub(super) fn recover(st: &mut AuthorityState) {
    let here = st.online_feet();
    if !st.wildlife.active_of(ENTITY_SANCTUM_WARDEN).is_empty()
        || !here
            .iter()
            .any(|(id, _)| st.route.dims.current(*id).dim == st.route.cur_dim)
    {
        return;
    }
    st.wildlife
        .clear_around(&[ENTITY_SANCTUM_WARDEN], [0.5, 65.0, 0.5], 1e9);
    st.wildlife.load(BlockPos::new(0, 65, 0).chunk());
    let _ = st.wildlife.spawn_with(
        ENTITY_SANCTUM_WARDEN,
        [500, 65_000, 500],
        Residency::Persistent,
    );
}

/// 首领场地台面上一层：掉到它下面就算离场。
fn off_stage(cell: [Coord; 3], buried: bool) -> bool {
    buried || cell[1] <= VOID_ARENA_CENTER[1] || !in_void_safe_arena(cell)
}

/// 首领已经离开场地或嵌进方块里（打不到了）就送回场地中心。
pub(super) fn bring_back(st: &mut AuthorityState, id: u64, pose: &mut ActorPose) {
    let cell = pose.pos_mm.map(|c| c.div_euclid(1_000));
    let buried = block_name_at(st, cell).is_some_and(|name| name != "base:air");
    if !off_stage(cell, buried) {
        return;
    }
    pose.pos_mm = [500, 65_000, 500];
    pose.vel_mm_s = [0; 3];
    st.wildlife.stride(id, *pose);
}

/// 朝 `feet` 走一拍。圣所首领身宽近两格，只看中心格会把身子探进掩体里，藏起来看不见。
pub(super) fn pursue(
    st: &mut AuthorityState,
    (id, pose): (u64, &mut ActorPose),
    feet: [f64; 3],
    (speed, hit_range): (i64, f64),
    void_arena: bool,
) {
    let can = |cell| match void_arena {
        true => body_fits(st, cell),
        false => can_stand_at(st, cell, false),
    };
    if let Some(next) = chase_pose(*pose, feet, speed, hit_range, CHASE_STEP_MS, can) {
        st.wildlife.stride(id, next);
        *pose = next;
    }
}

/// 场地里没人时有人进场：首领回到中心，免得一落地就挨打。
pub(super) fn recall(st: &mut AuthorityState, arena: &DimensionId) -> Result<()> {
    let online = st.online_feet();
    if online
        .iter()
        .any(|(id, _)| st.route.dims.current(*id).dim == *arena)
    {
        return Ok(());
    }
    st.in_dim(arena, |st| {
        for (id, mut pose) in st.wildlife.active_of(ENTITY_SANCTUM_WARDEN) {
            pose.pos_mm = [500, 65_000, 500];
            pose.vel_mm_s = [0; 3];
            st.wildlife.stride(id, pose);
        }
    })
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
mod tests;
