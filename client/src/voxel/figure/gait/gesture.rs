//! 自愿手势只借用左臂。右手一直由持物和使用动作控制，髋、膝和位移仍由步态控制。

use super::{Person, Pose};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, TAU};

/// 本机可播放的短手势。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// 举臂挥动两次。
    Wave,
    /// 沿人物抬头的方向伸臂。
    Point,
    /// 上臂前伸，前臂竖起示意停下。
    Halt,
}

impl Gesture {
    // 分量依次为抬肩、向外张臂、屈肘。骨架先绕自身横轴抬臂，再绕前后轴张开。
    fn sample(self, t: f32, pitch: f32) -> Vec3 {
        match self {
            Self::Wave => {
                let (swing, turn) = ((t - BLEND) * (TAU / 0.55)).sin_cos();
                Vec3::new(2.22 + 0.07 * turn, -0.62 - 0.36 * swing, 0.78 + 0.12 * turn)
            }
            Self::Point => Vec3::new(FRAC_PI_2 + pitch.clamp(-1., 1.) - 0.05, 0., 0.08),
            Self::Halt => Vec3::new(1.22, -0.18, 1.78),
        }
    }
}

/// 过渡持续时间和动作开始回落的时刻，秒。
const BLEND: f32 = 0.25;
const RELEASE: f32 = BLEND + 1.1;

#[derive(Clone, Copy)]
struct Arm {
    angle: Vec3,
    speed: Vec3,
}

impl Arm {
    /// 三次 Hermite 的起点项。接住上一帧的姿势和角速度，在有限时间内完全交给新轨迹。
    fn join(self, target: Vec3, t: f32) -> Vec3 {
        let u = t / BLEND;
        let rest = 1. - u;
        self.angle.lerp(target, u * u * (3. - 2. * u)) + self.speed * (t * rest * rest)
    }
}

/// 一个人的手势轨迹。只记录手臂的两个向量和过渡起点，不持有网格或外观资源。
#[derive(Default)]
pub struct GestureLayer {
    clip: Option<Gesture>,
    elapsed: f32,
    last: Option<Arm>,
    from: Option<Arm>,
}

impl GestureLayer {
    /// 选择手势。传入空值时从正在显示的角度平滑收回，反复取消不延长收手时间。
    pub fn select(&mut self, clip: Option<Gesture>) {
        if clip.is_none() && self.clip.is_none() {
            return;
        }
        self.clip = clip;
        self.elapsed = 0.;
        self.from = self.last;
    }

    /// 角色隐藏或离场时立即丢弃整个轨迹，回到画面时不补播手势。
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// 实际操作立即接管所需关节。左手空闲时仍可顺势收回，拉弓时再由双手动作覆盖。
    pub(super) fn apply(&mut self, person: &Person, pose: &mut Pose, dt: f32) {
        if person.climbing
            || person.swimming
            || person.flying
            || person.seated
            || person.prone
            || person.grounded == Some(false)
        {
            self.clear();
            return;
        }

        if person.acting || person.eating || person.draw > 0. {
            self.select(None);
        }

        let base = Vec3::new(pose.shoulder[0], pose.spread[0], pose.elbow[0]);
        let previous = self.last.unwrap_or(Arm {
            angle: base,
            speed: Vec3::ZERO,
        });
        if self.last.is_none() && self.clip.is_some() {
            self.from = Some(previous);
        }
        let dt = dt.max(0.);
        self.elapsed += dt;
        let time = self.elapsed;
        let mut angle = base;
        if let Some(clip) = self.clip {
            if time >= RELEASE + BLEND {
                self.clip = None;
            } else {
                let phase = ((time - RELEASE) / BLEND).max(0.);
                let weight = phase * phase * (3. - 2. * phase);
                angle = clip.sample(time, person.pitch).lerp(base, weight);
            }
        }
        if let Some(from) = self.from {
            if time >= BLEND {
                self.from = None;
            } else {
                angle = from.join(angle, time);
            }
        }

        self.last = Some(Arm {
            angle,
            speed: if dt > 0. {
                (angle - previous.angle) / dt
            } else {
                previous.speed
            },
        });
        [pose.shoulder[0], pose.spread[0], pose.elbow[0]] = angle.to_array();
    }
}
