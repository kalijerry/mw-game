//! 界核守卫的飞行招式：护盾在时绕场盘旋、按固定顺序俯冲；护盾破了每轮先落到场中挨打再起飞。
//!
//! 招式只由游戏时间决定，没有随机数。客户端从实体位置和速度就能看出状态，不另加线上字段。

use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_runtime::ActorPose;
use mw_session::PlayerId;

/// 护盾在时一轮：盘旋、俯冲、拉起。
const SHIELDED: [(Move, u64); 3] = [
    (Move::Circle, 5_500),
    (Move::Dive, 1_200),
    (Move::Climb, 1_300),
];
/// 护盾破后一轮：降落、落地、起飞、盘旋、俯冲、拉起。
const BROKEN: [(Move, u64); 6] = [
    (Move::Land, 1_500),
    (Move::Grounded, 7_000),
    (Move::Takeoff, 1_500),
    (Move::Circle, 4_500),
    (Move::Dive, 1_200),
    (Move::Climb, 1_800),
];
const CENTER: [f64; 3] = [0.5, 65.0, 0.5];
const CIRCLE_RADIUS: f64 = 14.0;
const CIRCLE_HEIGHT: f64 = 71.0;
const CIRCLE_RAD_PER_MS: f64 = 0.000_45;
/// 俯冲落点离场地中心最远这么多，免得冲出台面。
const DIVE_LIMIT: f64 = 21.0;
/// 俯冲途中离玩家这么近算撞上。
const DIVE_HIT_RANGE: f64 = 3.0;
const CRUISE_MM_S: f64 = 9_000.0;
const DIVE_MM_S: f64 = 18_000.0;
const MAX_STEP_MS: u64 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority::mainline) enum Move {
    Circle,
    Dive,
    Climb,
    Land,
    Grounded,
    Takeoff,
}

/// 本次开服内的飞行进度，不进存档：读档后从一轮开头接着打。
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::authority::mainline) struct Flight {
    since_ms: Option<u64>,
    shielded: bool,
    last_ms: u64,
    dive_at: Option<[f64; 3]>,
    struck: bool,
}

/// 开打（或破盾）后过了 `elapsed_ms`，现在该做哪一招。
fn plan(elapsed_ms: u64, shielded: bool) -> Move {
    let order: &[(Move, u64)] = if shielded { &SHIELDED } else { &BROKEN };
    let mut at = elapsed_ms % order.iter().map(|(_, ms)| ms).sum::<u64>();
    for &(step, ms) in order {
        if at < ms {
            return step;
        }
        at -= ms;
    }
    order[0].0
}

fn circle_point(now_ms: u64) -> [f64; 3] {
    let a = now_ms as f64 * CIRCLE_RAD_PER_MS;
    [
        CENTER[0] + CIRCLE_RADIUS * a.cos(),
        CIRCLE_HEIGHT,
        CENTER[2] + CIRCLE_RADIUS * a.sin(),
    ]
}

/// 俯冲落点：锁定那一刻玩家脚下，收在场地里、不低于台面。
fn dive_point(feet: [f64; 3]) -> [f64; 3] {
    let (dx, dz) = (feet[0] - CENTER[0], feet[2] - CENTER[2]);
    let far = dx.hypot(dz);
    let k = if far > DIVE_LIMIT {
        DIVE_LIMIT / far
    } else {
        1.0
    };
    [
        CENTER[0] + dx * k,
        feet[1].max(CENTER[1]),
        CENTER[2] + dz * k,
    ]
}

/// 朝 `goal` 最多走 `speed × dt`，返回带速度和朝向的新位姿。
fn toward(pose: ActorPose, goal: [f64; 3], speed_mm_s: f64, dt_ms: u64) -> ActorPose {
    let delta: [f64; 3] = [0, 1, 2].map(|k| goal[k] * 1_000.0 - pose.pos_mm[k] as f64);
    let far = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    let step = speed_mm_s * dt_ms as f64 / 1_000.0;
    let k = if far > step { step / far } else { 1.0 };
    let pos_mm: [Coord; 3] = [0, 1, 2].map(|i| pose.pos_mm[i] + (delta[i] * k).round() as Coord);
    let vel_mm_s = [0, 1, 2].map(|i| (delta[i] * k * 1_000.0 / dt_ms.max(1) as f64) as i32);
    let yaw_mdeg = if delta[0].hypot(delta[2]) > 1.0 {
        (delta[0].atan2(delta[2]).to_degrees().rem_euclid(360.0) * 1_000.0).round() as i32
    } else {
        pose.yaw_mdeg
    };
    ActorPose {
        pos_mm,
        vel_mm_s,
        yaw_mdeg,
    }
}

/// 推进一拍。返回当前招式，以及这一拍俯冲撞上的玩家。
pub(super) fn step(
    st: &mut AuthorityState,
    (id, pose): (u64, &mut ActorPose),
    shielded: bool,
    near: Option<(PlayerId, [f64; 3])>,
    now_ms: u64,
) -> (Move, Option<(PlayerId, [f64; 3])>) {
    let mut flight = st.story.mainline.flight;
    if flight.since_ms.is_none() || flight.shielded != shielded {
        flight = Flight {
            since_ms: Some(now_ms),
            shielded,
            last_ms: now_ms,
            ..Flight::default()
        };
    }
    let dt = now_ms.saturating_sub(flight.last_ms).min(MAX_STEP_MS);
    flight.last_ms = now_ms;
    let mut now_move = plan(now_ms - flight.since_ms.unwrap_or(now_ms), shielded);
    if now_move != Move::Dive {
        (flight.dive_at, flight.struck) = (None, false);
    } else if flight.dive_at.is_none() {
        flight.dive_at = near.map(|(_, feet)| dive_point(feet));
    }
    let (goal, speed) = match (now_move, flight.dive_at) {
        (Move::Dive, Some(at)) => (at, DIVE_MM_S),
        (Move::Land | Move::Grounded, _) => (CENTER, CRUISE_MM_S),
        _ => (circle_point(now_ms), CRUISE_MM_S),
    };
    // 没人可冲就接着盘旋。
    if now_move == Move::Dive && flight.dive_at.is_none() {
        now_move = Move::Circle;
    }
    let next = toward(*pose, goal, speed, dt);
    if next != *pose {
        st.wildlife.stride(id, next);
        *pose = next;
    }
    let hit = near.filter(|(_, feet)| {
        let at = pose.pos_mm.map(|c| c as f64 / 1_000.0);
        let d2: f64 = (0..3).map(|k| (at[k] - feet[k]).powi(2)).sum();
        now_move == Move::Dive && !flight.struck && d2 <= DIVE_HIT_RANGE * DIVE_HIT_RANGE
    });
    flight.struck |= hit.is_some();
    st.story.mainline.flight = flight;
    (now_move, hit)
}

#[cfg(test)]
mod tests;
