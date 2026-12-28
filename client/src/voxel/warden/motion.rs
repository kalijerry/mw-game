//! 动作：把“在做什么、做了多久”换成造型用的几个量。

use super::WardenPose;
use std::f32::consts::TAU;

/// 首领的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardenAction {
    /// 空中盘旋。
    Hover,
    /// 空中出招（俯冲）。
    Attack,
    /// 地面出招。
    Swipe,
    /// 降落。
    Land,
    /// 地面待机。
    Ground,
    /// 起飞。
    Takeoff,
    /// 受击。
    Hurt,
    /// 倒下。
    Die,
}

/// 一帧的量。角度是弧度，长度是 1/40 格。
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motion {
    /// 翅膀的上下摆，正为上扬。
    pub flap: f32,
    /// 收拢程度：0 展开，1 收起。
    pub fold: f32,
    /// 身子原地的上下起伏。离地高度归位置管，不在这里。
    pub bob: f32,
    /// 身子俯仰，正为抬头。
    pub pitch: f32,
    /// 腿收起的程度：1 为收在腹下。
    pub tuck: f32,
    /// 出招前探，1 为伸到最远。
    pub lunge: f32,
    /// 张嘴。
    pub open: f32,
    /// 倒下进度。
    pub collapse: f32,
    /// 护盾是否还在。
    pub shield: bool,
    /// 走着的钟，秒；护盾和尾巴按它转。
    pub clock: f32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Motion {
    /// 往 `next` 走 `k`（0..=1）。
    pub(super) fn toward(self, next: Self, k: f32) -> Self {
        let k = k.clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Self {
            flap: mix(self.flap, next.flap),
            fold: mix(self.fold, next.fold),
            bob: mix(self.bob, next.bob),
            pitch: mix(self.pitch, next.pitch),
            tuck: mix(self.tuck, next.tuck),
            lunge: mix(self.lunge, next.lunge),
            open: mix(self.open, next.open),
            collapse: mix(self.collapse, next.collapse),
            shield: next.shield,
            clock: next.clock,
        }
    }
}

pub(super) fn of(pose: &WardenPose, clock: f32) -> Motion {
    let t = pose.time;
    let beat = |hz: f32| (t * hz * TAU).sin();
    let mut m = Motion {
        shield: pose.shield,
        clock,
        ..Motion::default()
    };
    match pose.action {
        WardenAction::Hover => {
            m.flap = beat(0.7) * 0.5 + 0.1;
            m.bob = -beat(0.7) * 4.;
            m.tuck = 1.;
        }
        WardenAction::Attack | WardenAction::Swipe => {
            // 蓄势后仰，猛地前探，再收回。
            let p = (t % 1.6) / 1.6;
            let wind = smooth(p / 0.45) * (1. - smooth((p - 0.45) / 0.12));
            let strike = smooth((p - 0.45) / 0.12) * (1. - smooth((p - 0.75) / 0.25));
            m.flap = 0.1 + wind * 0.75 - strike * 0.45;
            m.pitch = wind * 0.3 - strike * 0.3;
            m.lunge = strike - wind * 0.35;
            m.open = smooth(p / 0.45) * (1. - smooth((p - 0.8) / 0.2));
            if pose.action == WardenAction::Attack {
                m.tuck = 1.;
            } else {
                m.fold = 0.3;
                m.flap += 0.25;
            }
        }
        WardenAction::Land => {
            let p = smooth(t / 1.4);
            m.tuck = 1. - smooth(t / 1.0);
            m.pitch = 0.35 * (1. - smooth((t - 0.8) / 0.6));
            m.fold = smooth((t - 1.2) / 0.5) * 0.3;
            m.flap = beat(1.6) * 0.45 * (1. - p) + 0.15 + 0.2 * p;
        }
        WardenAction::Ground => {
            m.fold = 0.3;
            m.flap = 0.35 + beat(0.3) * 0.08;
            m.bob = beat(0.3) * 1.2;
        }
        WardenAction::Takeoff => {
            let p = smooth((t - 0.45) / 1.0);
            let crouch = smooth(t / 0.45) * (1. - smooth((t - 0.45) / 0.2));
            m.bob = -10. * crouch;
            m.fold = 0.3 * (1. - smooth(t / 0.45));
            m.flap = if t < 0.45 {
                0.35 + 0.35 * smooth(t / 0.45)
            } else {
                0.7 * ((t - 0.45) * 1.6 * TAU).cos()
            };
            m.tuck = p;
            m.pitch = 0.25 * p;
        }
        WardenAction::Hurt => {
            let k = (1. - t / 0.45).clamp(0., 1.);
            m.pitch = 0.3 * k;
            m.lunge = -0.5 * k;
            m.open = k;
            m.fold = 0.3;
            m.flap = 0.35 + 0.3 * k;
        }
        WardenAction::Die => {
            m.collapse = smooth(t / 1.6);
            m.open = 1. - smooth((t - 0.6) / 1.0);
            m.flap = 0.7 * (1. - smooth(t / 0.5)) - 0.45 * m.collapse;
            m.fold = 0.3 * m.collapse;
            m.bob = -6. * smooth((t - 0.3) / 0.9);
            m.clock = t.min(0.3);
            m.shield = false;
        }
    }
    m
}
