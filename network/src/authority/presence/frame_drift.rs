//! 附着空间参考系的进入相对速度推导与弯曲环面被动滑移核算。
//!
//! 仅使用服务端权威的 `Placed` 姿态与 `FrameSample` 计算参考系表面速度与切向惯性项，
//! 不采信客户端自报速度；无运动参考系时严格保持 `physics::MAX_PASSIVE_SPEED` 上限。
use super::physics;
use mw_physics::{frame_accel, restore_ring_state, FrameSample, FIXED_DT};
use mw_space::{Grid, Mover, Placed};
use mw_wire::{MotionMode, MAX_REL_SPEED};

/// 点积辅助。
#[inline]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 向量模长平方。
#[inline]
fn len_sq(v: [f64; 3]) -> f64 {
    dot(v, v)
}

/// 按附着空间表面速度计算当前位置允许的最大被动滑移速度（格/秒）。
///
/// 静止空间或主世界仍严格受限于 `MAX_PASSIVE_SPEED`；旋转大环等运动参考系上
/// 仅抬高至服务端权威表面速度（不超过 `MAX_REL_SPEED`），不放宽无参考系限速。
pub(super) fn frame_passive_cap(placed: &Placed, pos_local: [f64; 3]) -> f32 {
    let world_p = placed.point_out(pos_local);
    let sv = placed.pose.surface_velocity(world_p);
    let surface_speed = len_sq(sv).sqrt() as f32;
    if surface_speed.is_finite() {
        physics::MAX_PASSIVE_SPEED
            .max(surface_speed)
            .min(MAX_REL_SPEED)
    } else {
        physics::MAX_PASSIVE_SPEED
    }
}

/// 在附着空间内计算单步合法的被动切向滑移位移（真实物理长度，格）。
///
/// 直格空间直接复用 `physics::passive_drift`；弯曲环面先经 `restore_ring_state`
/// 还原真实半径与正交基底后再采样 `frame_accel`，避免把展开格子坐标 `[u, h, s]` 当作半径。
pub(super) fn passive_drift_placed(
    placed: &Placed,
    sample: &FrameSample,
    pos_local: [f32; 3],
    prev_vel: [f32; 3],
    prev_mode: MotionMode,
    dt: f32,
) -> [f32; 3] {
    let Grid::Ring(_) = placed.grid else {
        return physics::passive_drift(sample, pos_local, prev_vel, prev_mode, dt);
    };
    if !dt.is_finite() || dt <= 0.0 {
        return [0.0; 3];
    }
    let step_dt = f64::from(dt).min(0.35);
    let coasting = matches!(prev_mode, MotionMode::Passive | MotionMode::FreeFloat);
    let mut cur_v = if coasting {
        prev_vel.map(f64::from)
    } else {
        [0.0; 3]
    };
    let mut cur_p = pos_local.map(f64::from);
    let has_vel = coasting && prev_vel.iter().any(|c| c.abs() > physics::VEL_EPS);
    let phys0 = restore_ring_state(
        &placed.grid,
        Mover {
            at: cur_p,
            velocity: cur_v,
        },
    );
    let a0 = frame_accel(sample, phys0.pos_local, phys0.vel_local);
    let has_tangent_accel =
        dot(a0, phys0.axes[0]).hypot(dot(a0, phys0.axes[2])) > f64::from(physics::VEL_EPS);
    if !has_vel && !has_tangent_accel {
        return [0.0; 3];
    }
    let cap = f64::from(frame_passive_cap(placed, cur_p));
    let steps = ((step_dt / FIXED_DT).ceil() as u32).clamp(1, 48);
    let sub_dt = step_dt / f64::from(steps);
    let mut drift = [0.0f64; 3];
    for _ in 0..steps {
        let phys = restore_ring_state(
            &placed.grid,
            Mover {
                at: cur_p,
                velocity: [cur_v[0], 0.0, cur_v[2]],
            },
        );
        let a_sub = frame_accel(sample, phys.pos_local, phys.vel_local);
        // 仅累加切向惯性位移；竖直方向仍由 Budget 的下落上限严格管控。
        for i in [0, 2] {
            let a_axis = dot(a_sub, phys.axes[i]);
            cur_v[i] = (cur_v[i] + a_axis * sub_dt).clamp(-cap, cap);
            drift[i] += cur_v[i] * sub_dt;
        }
        let step = placed.grid.pace(cur_p, [cur_v[0], 0.0, cur_v[2]]);
        cur_p[0] += step[0] * sub_dt;
        cur_p[2] += step[2] * sub_dt;
    }
    drift.map(|d| d as f32)
}

/// 管道化路径核对时，仅在附着空间内延续服务端确认的被动滑移模式，主世界仍按 `Active` 起算。
pub(super) fn path_mode(p: &super::Entry, step: &mw_wire::PathStep) -> MotionMode {
    if p.pose.aboard.is_some() && step.pose.aboard.is_some() {
        p.mode
    } else {
        MotionMode::Active
    }
}

/// 主世界单步被动滑移位移：优先使用服务端 `Placed::leave` 算出的离舱惯性额度，不叠加放大。
pub(super) fn overworld_passive(
    p: &super::Entry,
    sample: &FrameSample,
    from: [f64; 3],
    mode: MotionMode,
    dt: f32,
) -> [f32; 3] {
    let carry = p.budget.carry_passive(dt);
    if carry != [0.0; 3] {
        carry
    } else {
        physics::passive_drift(sample, from.map(|v| v as f32), p.rel_vel, mode, dt)
    }
}

/// 跨空间脱离（`let_go_adrift`）时把服务端 `Placed::leave` 速度同步写入位姿与惯性额度。
pub(super) fn apply_detach(
    entry: &mut super::Entry,
    feet: [f64; 3],
    vel: Option<[f32; 3]>,
    cap: f32,
) {
    (entry.pose.aboard, entry.pose.feet) = (None, feet);
    if let Some(v) = vel {
        entry.budget.set_carry([v[0], v[2]], cap);
        (entry.rel_vel, entry.mode) = (v, MotionMode::Passive);
        entry.version = entry.version.saturating_add(1);
    }
}

/// 离开附着空间时由服务端 `Placed::leave` 推导外层世界速度。
///
/// 仅继承服务端已确认的 `Passive` / `FreeFloat` 速度（主动行走速度不滚雪球），
/// 不采信客户端自报速度。
pub(super) fn leave_vel(
    from: &Placed,
    from_local_at: [f64; 3],
    prev_vel: [f32; 3],
    prev_mode: MotionMode,
) -> [f32; 3] {
    let keep = if matches!(prev_mode, MotionMode::Passive | MotionMode::FreeFloat) {
        prev_vel.map(f64::from)
    } else {
        [0.0; 3]
    };
    from.leave(Mover {
        at: from_local_at,
        velocity: keep,
    })
    .velocity
    .map(|v| (v as f32).clamp(-MAX_REL_SPEED, MAX_REL_SPEED))
}

/// 核对上下附着空间或跨空间切换时的权威运动模式与局部相对速度，并同步离舱惯性额度。
pub(super) fn switch_with_budget(
    budget: &mut super::motion::Budget,
    from: Option<(&Placed, [f64; 3])>,
    to: Option<&Placed>,
    new_eye: [f64; 3],
    prev: ([f32; 3], MotionMode),
    step: (bool, [f32; 3], f32),
    normal_cap: f32,
) -> (MotionMode, [f32; 3]) {
    let (mode, vel) = switch_motion(from, to, new_eye, prev, step);
    let left_to_world = from.is_some() && to.is_none();
    if left_to_world && matches!(mode, MotionMode::Passive | MotionMode::FreeFloat) {
        budget.set_carry([vel[0], vel[2]], normal_cap);
    } else {
        budget.clear_carry();
    }
    (mode, vel)
}

/// 核对上下附着空间或跨空间切换时的权威运动模式与局部相对速度。
pub(super) fn switch_motion(
    from: Option<(&Placed, [f64; 3])>,
    to: Option<&Placed>,
    new_eye: [f64; 3],
    prev: ([f32; 3], MotionMode),
    (free_float, way, dt): (bool, [f32; 3], f32),
) -> (MotionMode, [f32; 3]) {
    let Some(to_placed) = to else {
        if let Some((from_placed, from_local_eye)) = from {
            let vel = leave_vel(from_placed, from_local_eye, prev.0, prev.1);
            let mode = if free_float {
                MotionMode::FreeFloat
            } else {
                MotionMode::Passive
            };
            return (mode, vel);
        }
        return physics::infer_motion(false, free_float, way, [0.0; 3], dt);
    };
    entry_motion(
        from, to_placed, new_eye, prev.0, prev.1, free_float, way, dt,
    )
}

/// 计算玩家进入或切换至附着空间 `to` 时的权威运动模式与局部相对速度。
///
/// 仅继承服务端已确认的 `Passive` / `FreeFloat` 速度（主动行走速度不滚雪球）；
/// 当目标参考系表面存在显著运动时，将外层速度减去参考系表面速度后转入局部基底，
/// 并标记为 `Passive`，使随后的摩擦减速过程不被误判为主动超速。
#[allow(clippy::too_many_arguments)]
pub(super) fn entry_motion(
    from: Option<(&Placed, [f64; 3])>,
    to: &Placed,
    new_eye: [f64; 3],
    prev_vel: [f32; 3],
    prev_mode: MotionMode,
    free_float: bool,
    way: [f32; 3],
    dt: f32,
) -> (MotionMode, [f32; 3]) {
    let keep = if matches!(prev_mode, MotionMode::Passive | MotionMode::FreeFloat) {
        prev_vel.map(f64::from)
    } else {
        [0.0; 3]
    };
    let outer_vel = match from {
        Some((from_placed, from_local_eye)) => {
            from_placed
                .leave(Mover {
                    at: from_local_eye,
                    velocity: keep,
                })
                .velocity
        }
        None => keep,
    };
    let sv = to.pose.surface_velocity(new_eye);
    let moving = len_sq(sv) > f64::from(physics::VEL_EPS * physics::VEL_EPS);
    if !moving && !free_float {
        return physics::infer_motion(false, false, way, [0.0; 3], dt);
    }
    let inner = to.enter(Mover {
        at: new_eye,
        velocity: outer_vel,
    });
    let vel = inner
        .velocity
        .map(|v| (v as f32).clamp(-MAX_REL_SPEED, MAX_REL_SPEED));
    let mode = if free_float {
        MotionMode::FreeFloat
    } else {
        MotionMode::Passive
    };
    (mode, vel)
}
