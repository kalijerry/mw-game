//! 掉落物每堆休眠与唤醒状态机：静止满 18 步休眠，每 6 步轻量复检脚下支撑防悬空。

use crate::drops::ItemDrop;
use crate::env::DropEnv;
use crate::motion_state::{DropMotionState, FLAG_ON_GROUND, FLAG_SLEEPING};
use crate::physics::{face_probe_bounds, Field};
use crate::shape::probe_hit;

/// 判定进入或打破休眠的线速度平方阈值（`|v| < 0.02` 格/秒）。
const SLEEP_SPEED_SQ: f32 = 0.02 * 0.02;

/// 连续贴地静止多少个 120 Hz 子步（0.15 s）后进入休眠。
pub(crate) const SLEEP_STEPS: u16 = 18;

/// 休眠期间执行轻量支撑复检的步数间隔（每 6 步 = 50 ms）。
pub(crate) const SUPPORT_RECHECK_INTERVAL: u16 = 6;

fn speed_sq(vel: [f32; 3]) -> f32 {
    vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]
}

/// 清除休眠标志与静止计数（保留接触脉冲与其他瞬态状态）。
pub(crate) fn wake(state: &mut DropMotionState) {
    state.flags &= !FLAG_SLEEPING;
    state.rest_steps = 0;
}

/// 沿当前重力（含可选环面朝甲板加速度）受压方向探测是否存在支撑格。
fn has_support(pos: [f64; 3], env: &DropEnv, field: &dyn Field) -> bool {
    let mut g = env.frame.gravity_local;
    if env.deck_pull.is_finite() && env.deck_pull > 0.0 {
        g[1] -= env.deck_pull;
    }
    for (axis, &ga) in g.iter().enumerate() {
        let sign = if ga < 0.0 {
            -1.0f32
        } else if ga > 0.0 {
            1.0f32
        } else {
            continue;
        };
        let (p_min, p_max) = face_probe_bounds(pos, axis, sign);
        if probe_hit(field, p_min, p_max).is_some() {
            return true;
        }
    }
    false
}

/// 若掉落物处于有效休眠态则返回 `true` 以跳过本子步完整扫掠与求解。
///
/// 当参考系非静止、受到外力速度或每 6 步复检发现支撑消失时立即唤醒并返回 `false`。
pub(crate) fn skip_if_sleeping(
    d: &ItemDrop,
    field: &dyn Field,
    env: &DropEnv,
    state: &mut DropMotionState,
) -> bool {
    if (state.flags & FLAG_SLEEPING) == 0 {
        return false;
    }
    if !env.frame.is_stationary() || speed_sq(d.vel) >= SLEEP_SPEED_SQ {
        wake(state);
        return false;
    }
    let next = state.rest_steps.saturating_add(1);
    if next >= SLEEP_STEPS + SUPPORT_RECHECK_INTERVAL {
        state.rest_steps = SLEEP_STEPS;
        if !has_support(d.pos, env, field) {
            state.flags &= !FLAG_ON_GROUND;
            wake(state);
            return false;
        }
    } else {
        state.rest_steps = next;
    }
    true
}

/// 在确认贴地且未回弹后更新连续静止计数；满 18 步置 `FLAG_SLEEPING` 并清零残余速度。
pub(crate) fn update_rest_state(d: &mut ItemDrop, env: &DropEnv, state: &mut DropMotionState) {
    if env.frame.is_stationary() && speed_sq(d.vel) < SLEEP_SPEED_SQ {
        let next = state.rest_steps.saturating_add(1);
        if next >= SLEEP_STEPS {
            state.rest_steps = SLEEP_STEPS;
            state.flags |= FLAG_SLEEPING;
            d.vel = [0.0; 3];
        } else {
            state.rest_steps = next;
        }
    } else {
        wake(state);
    }
}
