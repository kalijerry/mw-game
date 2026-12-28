//! 走位：追击、占位、横过舷侧、蛇形和后撤。

use crate::angle::{atan2, flat_len, wrap};
use crate::captain::{Memory, Phase};
use crate::orders::Telegraph;
use crate::profile::{Profile, SkillSpec};
use crate::sight::{Contact, OwnShip};
use mw_gunnery::{Angle, DEGREE};

/// 近到这个距离就转开，免得撞上。
const COLLISION: f64 = 80.0;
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

/// 对手在船首右侧多少度时能开火的炮最多；从舷正横往两头找，取离正横最近的。
fn best_bearing(own: &OwnShip) -> Angle {
    let count = |bearing: Angle| {
        // 船首右侧 `bearing` 度换成局部方位角。
        let local = wrap(bearing - 90 * DEGREE);
        own.guns
            .iter()
            .filter(|g| {
                let mount = g.turret.mount;
                wrap(local - mount.facing().yaw()).abs() <= mount.caliber().spec().half_arc
            })
            .count()
    };
    let mut best = (90 * DEGREE, count(90 * DEGREE));
    for off in (15..=75).step_by(15) {
        for bearing in [90 - off, 90 + off] {
            let n = count(bearing * DEGREE);
            if n > best.1 {
                best = (bearing * DEGREE, n);
            }
        }
    }
    best.0
}

/// 打这一舷（`side` 为 1 时对手在右）有多好。
fn side_score(
    side: f64,
    course: Angle,
    now: Angle,
    own: &OwnShip,
    target: &Contact,
    skill: &SkillSpec,
) -> f64 {
    let turn = f64::from(wrap(course - now).abs()) / 180_000.0;
    let damage = if side > 0.0 {
        own.condition.starboard
    } else {
        own.condition.port
    };
    let mut score = -turn - damage;
    if skill.crosses_bow {
        // 航向指向对手船头前方的那一舷更好。
        let bow = target.pose.way_out([0.0, 0.0, -1.0]);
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
    let to = [0, 1, 2].map(|a| target.point(0.5)[a] - own.pose.at[a]);
    let distance = flat_len(to);
    let toward = atan2(to[2], to[0]);
    let now = heading(own);
    let want = profile.style.range();
    let (mut course, telegraph) = if memory.phase == Phase::Withdraw {
        (wrap(toward + 180 * DEGREE), Telegraph::Full)
    } else if distance < COLLISION {
        (
            wrap(toward + 120 * memory.side.signum() as Angle * DEGREE),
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
        let bearing = best_bearing(own);
        // 太远就把航向往对手偏，太近就往外偏。
        let closing = (((distance - want) / want).clamp(-1.0, 1.0) * 60_000.0) as Angle;
        let course = |side: f64| wrap(toward - side as Angle * (bearing - closing));
        let score = |side: f64| side_score(side, course(side), now, own, target, &skill);
        if score(-memory.side) > score(memory.side) + SIDE_MARGIN {
            memory.side = -memory.side;
        }
        let speed = if distance > want * 1.15 {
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
