//! 走位：追击、占位、横过舷侧、蛇形和后撤。

use crate::angle::{atan2, flat_len, wrap};
use crate::captain::{Memory, Phase};
use crate::orders::Telegraph;
use crate::profile::{Profile, Style};
use crate::sight::{Contact, OwnShip};
use mw_gunnery::{Angle, DEGREE};

/// 两艘百格长的船迎头相遇时，给船首和舷侧留出余量。
const CLEARANCE: f64 = 105.0;
/// 提前约一个满舵转直角的时间避碰。
const LOOKOUT_S: f64 = 15.0;
/// 蛇形一个来回的时长。
const WEAVE_MS: u64 = 20_000;
/// 舵打满对应的航向差。
const FULL_RUDDER: f64 = 30_000.0;
/// 换舷要好出这么多分才换，避免来回摆。
const SIDE_MARGIN: f64 = 0.3;

/// 船首的世界方位角。船首朝局部 `-z`。
fn heading(own: &OwnShip) -> Angle {
    let bow = own.pose.way_out([0.0, 0.0, -1.0]);
    atan2(bow[2], bow[0])
}

/// 照当前相对速度直航，未来一段时间两船最近会离多远。
fn closest_pass(to: [f64; 3], relative: [f64; 3]) -> f64 {
    let dot = |v: [f64; 3]| v[0] * relative[0] + v[2] * relative[2];
    let speed_sq = dot(relative);
    if speed_sq == 0.0 {
        return flat_len(to);
    }
    let t = (-dot(to) / speed_sq).clamp(0.0, LOOKOUT_S);
    flat_len([0, 1, 2].map(|a| to[a] + relative[a] * t))
}

/// 这一舷正横有多少炮能打。
fn broadside(own: &OwnShip, side: f64) -> usize {
    let local = if side > 0.0 { 0 } else { 180 * DEGREE };
    own.guns
        .iter()
        .filter(|g| {
            let mount = g.turret.mount;
            wrap(local - mount.facing().yaw()).abs() <= mount.caliber().spec().half_arc
        })
        .count()
}

/// 打这一舷（`side` 为 1 时对手在右）有多好。
fn side_score(
    side: f64,
    course: Angle,
    now: Angle,
    own: &OwnShip,
    moving_bow: Option<[f64; 3]>,
) -> f64 {
    let turn = f64::from(wrap(course - now).abs()) / 180_000.0;
    let damage = if side > 0.0 {
        own.condition.starboard
    } else {
        own.condition.port
    };
    let guns = broadside(own, side) as f64 / own.guns.len().max(1) as f64;
    let mut score = guns - turn - damage;
    if let Some(bow) = moving_bow {
        // 航向指向对手船头前方的那一舷更好。
        let (sin, cos) = mw_gunnery::sin_cos(course);
        score += 0.8 * (bow[0] * cos + bow[2] * sin);
    }
    score
}

/// 返回车钟和舵。
pub(crate) fn steer(
    memory: &mut Memory,
    now_ms: u64,
    own: &OwnShip,
    target: &Contact,
    profile: Profile,
    seed: u64,
) -> (Telegraph, f32) {
    let skill = profile.skill.spec();
    let to = target.relative_point(own.pose.at, 0.5);
    let relative = [0, 1, 2].map(|a| target.pose.velocity[a] - own.pose.velocity[a]);
    let distance = flat_len(to);
    let toward = atan2(to[2], to[0]);
    let now = heading(own);
    let want = profile.style.range();
    let (mut course, telegraph) = if memory.phase == Phase::Withdraw {
        (wrap(toward + 180 * DEGREE), Telegraph::Full)
    } else if closest_pass(to, relative) < CLEARANCE {
        // 追击时向来船另一侧让路。已在转舵占位就沿选定的舷侧转到底，
        // 否则直航预测会在让路与占位之间反复抢舵。
        let bearing = wrap(toward - now);
        if memory.phase == Phase::Approach && bearing != 0 {
            memory.side = f64::from(bearing.signum());
        }
        (
            wrap(toward - 120 * memory.side as Angle * DEGREE),
            Telegraph::Full,
        )
    } else if distance > want * 1.4 {
        memory.phase = Phase::Approach;
        // 朝对手将要到的地方追。
        let ahead = (distance / 30.0).min(20.0);
        let lead = [0, 1, 2].map(|a| to[a] + target.pose.velocity[a] * ahead);
        (atan2(lead[2], lead[0]), Telegraph::Full)
    } else {
        memory.phase = Phase::Engage;
        // 保距时沿切线航行。炮塔射界只参与选舷，否则斜向抢射会一直逼近。
        // 提前照准数秒后的相对方位，补偿船绕行时转舵跟不上视线的偏差。
        let ahead = [0, 1, 2].map(|a| to[a] + relative[a] * 8.0);
        let future_bearing = atan2(ahead[2], ahead[0]);
        let closing = (((distance - want) / want).clamp(-1.0, 1.0) * 60_000.0) as Angle;
        let course = |side: f64| wrap(future_bearing - side as Angle * (90 * DEGREE - closing));
        // 只抢向前航行的船头。绕静止目标时不能为追船头反复换舷。
        let bow = target.pose.way_out([0.0, 0.0, -1.0]);
        let forward = |v: [f64; 3]| bow[0] * v[0] + bow[2] * v[2];
        let moving_bow = (skill.crosses_bow && forward(target.pose.velocity) > 0.0).then_some(bow);
        let score = |side: f64| side_score(side, course(side), now, own, moving_bow);
        if score(-memory.side) > score(memory.side) + SIDE_MARGIN {
            memory.side = -memory.side;
        }
        let crossing = moving_bow.is_some() && forward(to) > 0.0;
        let opening = profile.style == Style::Skirmisher && distance < want * 0.85;
        let speed = if distance > want * 1.15 || opening || crossing {
            Telegraph::Full
        } else {
            Telegraph::Half
        };
        (course(memory.side), speed)
    };
    if skill.weave > 0 && memory.phase != Phase::Approach {
        // 三角波，相位由种子错开。
        let t = (now_ms + seed % WEAVE_MS) % WEAVE_MS;
        let wave = 1.0 - 4.0 * (t as f64 / WEAVE_MS as f64 - 0.5).abs();
        course = wrap(course + (f64::from(skill.weave) * wave) as Angle);
    }
    // 方位角增大是右转；角速度绕 +y 为正是左转。提前按转向速度回舵。
    let turning = -own.pose.spin[1].to_degrees() * f64::from(DEGREE);
    let error = f64::from(wrap(course - now)) - turning * 2.0;
    (telegraph, (error / FULL_RUDDER).clamp(-1.0, 1.0) as f32)
}
