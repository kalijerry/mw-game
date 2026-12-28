//! 动作到关节角度。

use super::SentinelPose;
use std::f32::consts::TAU;

/// 在做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SentinelAction {
    /// 持戟站着。
    Idle,
    /// 迈步。
    Walk,
    /// 举戟下劈，一轮 [`SWING`] 秒。
    Attack,
    /// 跪下扑倒。
    Die,
}

/// 一轮挥砍的秒数，和服务端的出手间隔一致。
pub(super) const SWING: f32 = 1.2;

/// 各关节这一刻的角度（弧度）和整体量。
pub(super) struct Motion {
    /// 迈腿幅度，左右反号。
    pub stride: f32,
    /// 上身前倾。
    pub lean: f32,
    /// 持戟的胳膊往前抬多少。
    pub arm: f32,
    /// 另一只胳膊。
    pub off_arm: f32,
    /// 戟相对手的角度。
    pub halberd: f32,
    /// 屈膝下沉，单位。
    pub sink: f32,
    /// 扑倒的角度。
    pub fall: f32,
    /// 肩上碎岩离原位掉下多少，单位。
    pub drop: f32,
    /// 碎岩浮动的钟。
    pub bob: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn of(pose: &SentinelPose, stride: f32) -> Motion {
    let t = pose.time;
    let mut m = Motion {
        stride: 0.,
        lean: 0.,
        arm: -0.3,
        off_arm: 0.,
        halberd: 0.,
        sink: 0.,
        fall: 0.,
        drop: 0.,
        bob: (t * TAU / 3.).sin(),
    };
    match pose.action {
        SentinelAction::Idle => {}
        SentinelAction::Walk => {
            m.stride = stride.sin() * 0.45;
            m.off_arm = m.stride * 0.6;
            m.lean = -0.08;
        }
        SentinelAction::Attack => {
            let p = t.rem_euclid(SWING) / SWING;
            // 抬戟、劈下、收回。
            let raise = ease(p / 0.45) - ease((p - 0.45) / 0.15);
            let chop = ease((p - 0.45) / 0.15) - ease((p - 0.7) / 0.3);
            m.arm = -0.3 - 2.0 * raise - 0.8 * chop;
            m.halberd = 0.9 * raise - 1.0 * chop;
            m.off_arm = -0.9 * raise - 0.4 * chop;
            m.lean = 0.12 * raise - 0.32 * chop;
            m.stride = 0.35 * (raise + chop);
        }
        SentinelAction::Die => {
            let kneel = ease(t / 0.5);
            let topple = ease((t - 0.45) / 0.55);
            m.sink = 14. * kneel;
            m.lean = -0.35 * kneel;
            m.arm = -0.3 + 0.9 * kneel;
            m.halberd = -1.2 * topple;
            m.fall = 1.45 * topple;
            m.drop = 40. * ease(t / 0.8);
            m.bob = 0.;
        }
    }
    m
}
