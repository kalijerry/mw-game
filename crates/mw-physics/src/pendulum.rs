//! 单根不可伸长的无质量绳。外层惯性系、单位质量，张力只拉不推。
//! 每步先试自由飞行；持续张紧时沿球面推进，避免每步把切速投影短一截。
//! 地形由调用方以实际碰撞体扫掠到返回位置。没有隐含的约束缓存。

use crate::math::{add, all_finite, dot, scale, sub, Vec3};
use crate::{InertialState, FIXED_DT as DT};
use mw_space::Placed;

/// 绳长下限（格），避免零半径奇点。
pub const MIN_LENGTH: f64 = 0.5;
/// 允许的收放速率上限（格/秒）。
pub const REEL_SPEED: f64 = 4.0;
/// 摆荡加速度上限（格/秒²）。
pub const DRIVE_ACCEL: f64 = 18.0;

/// 一个物理步的外部控制。默认不驱动、不收放、无阻尼。
#[derive(Clone, Copy, Debug, Default)]
pub struct RopeInput {
    /// 有符号的目标绳速（格/秒），负值收绳。
    pub reel: f64,
    /// 期望的外层加速度，只有张紧时的切向分量生效。
    pub drive: [f64; 3],
    /// 线性阻尼率（每秒），松弛时相对外层，张紧时相对锚点。
    pub damping: f64,
}

/// 无地形阻挡时的步末结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeStep {
    /// 外层位置和速度，脱绳时可原样保留。
    pub body: InertialState,
    /// 限速和行程限制后的绳长。
    pub length: f64,
    /// 本步是否触及长度上限。
    pub taut: bool,
}

/// 附着空间格子中的固定点，转成外层位置和速度（含弯曲格子、旋转和平移）。
#[must_use]
pub fn space_anchor(space: &Placed, local: [f64; 3]) -> InertialState {
    let pos = space.point_out(local);
    InertialState {
        pos,
        vel: space.pose.surface_velocity(pos),
    }
}

fn tangent(v: Vec3, n: Vec3) -> Vec3 {
    sub(v, scale(n, dot(v, n)))
}

fn drive(v: Vec3, n: Vec3) -> Vec3 {
    let t = tangent(v, n);
    let squared = dot(t, t);
    if squared > DRIVE_ACCEL * DRIVE_ACCEL {
        scale(t, DRIVE_ACCEL / squared.sqrt())
    } else {
        t
    }
}

/// 球面漂移。绕垂直于 (n,u) 的轴同时旋转半径与切速，半角正切为 |u|dt/(2L)。
/// 无三角函数或迭代。定长时 Δr = dt (u + u')/2，漂移不改变动能。
fn drift(n: Vec3, u: Vec3, length: f64) -> (Vec3, Vec3) {
    let h = DT / length;
    let speed2 = dot(u, u);
    let w2 = 0.25 * h * h * speed2;
    let inv = (1.0 + w2).recip();
    let c = (1.0 - w2) * inv;
    let k = h * inv;
    (
        add(scale(n, c), scale(u, k)),
        sub(scale(u, c), scale(n, k * speed2)),
    )
}

/// 推进一个 120 Hz 物理步。传入相邻两步的权威锚点样本和外层重力。
/// 非法输入返回 `None`，调用方应解绳，绝不把无效状态写回玩家。
#[must_use]
pub fn step(
    body: InertialState,
    [start, end]: [InertialState; 2],
    length: f64,
    gravity: [f64; 3],
    input: RopeInput,
) -> Option<RopeStep> {
    if !length.is_finite()
        || length < MIN_LENGTH
        || !input.damping.is_finite()
        || input.damping < 0.0
        || !input.reel.is_finite()
        || !all_finite(input.drive)
        || !all_finite(gravity)
        || ![body, start, end]
            .iter()
            .all(|s| all_finite(s.pos) && all_finite(s.vel))
    {
        return None;
    }
    let next = (length + DT * input.reel.clamp(-REEL_SPEED, REEL_SPEED)).max(MIN_LENGTH);
    let rate = (next - length) / DT;
    let drag = (1.0 + DT * input.damping).recip();
    let r = sub(body.pos, start.pos);
    let relative = sub(body.vel, start.vel);
    let half = scale(gravity, 0.5 * DT);
    let at_limit = dot(r, r) >= (length - 2e-5).powi(2);
    // 试探必须完全独立于锚点速度，尤其在锚点向质点靠近、绳子刚松开时。
    let free = add(scale(body.vel, drag), half);
    // 先在锚点附近判断松紧，大坐标只在写回位置时舍入。
    let predicted = add(r, sub(scale(free, DT), sub(end.pos, start.pos)));
    let d2 = dot(predicted, predicted);
    let taut = d2 >= next * next;
    let (pos, vel) = if !taut {
        (add(body.pos, scale(free, DT)), add(free, half))
    } else if !at_limit || dot(r, predicted) <= 0.0 {
        // 首次绷紧：非弹性捕获，只去掉超过放绳速度的向外分量，不给绳子推力。
        let n = scale(predicted, d2.sqrt().recip());
        let v = add(free, half);
        let excess = (dot(sub(v, end.vel), n) - rate).max(0.0);
        (add(end.pos, scale(n, next)), sub(v, scale(n, excess)))
    } else {
        let n = scale(r, dot(r, r).sqrt().recip());
        // 对称半步重力冲量，锚点变速只扣一次。收放中按角动量换算切速。
        let kick = sub(half, scale(sub(end.vel, start.vel), 0.5));
        let velocity = add(scale(relative, drag), scale(drive(input.drive, n), DT));
        let u = tangent(add(velocity, kick), n);
        let (normal, turned) = drift(n, u, next);
        let speed = add(scale(turned, length / next), tangent(kick, normal));
        (
            add(end.pos, scale(normal, next)),
            add(end.vel, add(speed, scale(normal, rate))),
        )
    };
    (all_finite(pos) && all_finite(vel)).then_some(RopeStep {
        body: InertialState { pos, vel },
        length: next,
        taut,
    })
}
