//! 瞄准解算：用舰炮规则同一套弹道反推仰角。

use mw_gunnery::{sin_cos, Angle, CaliberSpec, Flight, WorldPoint, STEP_HZ};

/// 解算最多模拟多久。
const HORIZON_STEPS: u32 = 20 * STEP_HZ;

/// 一门炮的弹道条件。
#[derive(Clone, Copy)]
pub(crate) struct Ballistic {
    pub speed: f64,
    /// 出膛点到俯仰轴心的距离。
    pub reach: f64,
    pub spec: CaliberSpec,
}

impl Ballistic {
    /// 以 `pitch` 打出，走到水平距离 `along` 时相对轴心的高度和用时。
    fn rise_at(&self, pitch: Angle, along: f64) -> Option<(f64, f64)> {
        let (sin, cos) = sin_cos(pitch);
        let start = [cos * self.reach, sin * self.reach, 0.0];
        if start[0] >= along {
            return Some((sin / cos * along, 0.0));
        }
        let mut flight = Flight {
            at: WorldPoint::new([0; 3], start),
            velocity: [cos * self.speed, sin * self.speed, 0.0],
        };
        let mut last = start;
        for step in 1..=HORIZON_STEPS {
            flight.step(self.spec.drag);
            let now = flight.at.from_origin([0.0; 3]);
            if now[0] >= along {
                let t = (along - last[0]) / (now[0] - last[0]);
                let time = (f64::from(step - 1) + t) / f64::from(STEP_HZ);
                return Some((last[1] + (now[1] - last[1]) * t, time));
            }
            last = now;
        }
        None
    }

    /// 打到水平距离 `along`、高度差 `rise` 处要的仰角和飞行秒数；够不着为 `None`。
    pub(crate) fn lay(&self, along: f64, rise: f64) -> Option<(Angle, f64)> {
        let (mut low, mut high) = (self.spec.min_pitch, self.spec.max_pitch);
        if self.rise_at(high, along).is_none_or(|(y, _)| y < rise) {
            return None;
        }
        while low < high {
            let mid = low + (high - low) / 2;
            if self.rise_at(mid, along).is_some_and(|(y, _)| y >= rise) {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        self.rise_at(low, along).map(|(_, time)| (low, time))
    }

    /// 以 `pitch` 打出后落到高度差 `rise` 时的水平距离。
    pub(crate) fn fall_range(&self, pitch: Angle, rise: f64) -> Option<f64> {
        let (sin, cos) = sin_cos(pitch);
        let mut flight = Flight {
            at: WorldPoint::new([0; 3], [cos * self.reach, sin * self.reach, 0.0]),
            velocity: [cos * self.speed, sin * self.speed, 0.0],
        };
        for _ in 0..HORIZON_STEPS {
            flight.step(self.spec.drag);
            let now = flight.at.from_origin([0.0; 3]);
            if now[1] <= rise && flight.velocity[1] < 0.0 {
                return Some(now[0]);
            }
        }
        None
    }
}
