//! 瞄准解算：用舰炮规则同一套弹道反推仰角。

use mw_gunnery::{sin_cos, Angle, Caliber, Flight, WorldPoint, STEP_HZ};
use std::sync::OnceLock;

/// 解算最多模拟多久。
const HORIZON_STEPS: u32 = 20 * STEP_HZ;

/// 每步的单位初速位移和重力下落量。舰炮的阻力按速度等比例衰减，
/// 因而同口径只用飞一次，二分仰角时按初速缩放水平位移即可。
fn trajectory(caliber: Caliber) -> &'static [[f64; 2]] {
    static LIGHT: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    static HEAVY: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    let table = match caliber {
        Caliber::Light => &LIGHT,
        Caliber::Heavy => &HEAVY,
    };
    table.get_or_init(|| {
        let mut flight = Flight {
            at: WorldPoint::new([0; 3], [0.0; 3]),
            velocity: [1.0, 0.0, 0.0],
        };
        let mut samples = vec![[0.0, 0.0]];
        for _ in 0..HORIZON_STEPS {
            flight.step(caliber.spec().drag);
            let [distance, drop, _] = flight.at.from_origin([0.0; 3]);
            samples.push([distance, drop]);
        }
        samples
    })
}

/// 一门炮的弹道条件。
#[derive(Clone, Copy)]
pub(crate) struct Ballistic {
    pub speed: f64,
    /// 出膛点到俯仰轴心的距离。
    pub reach: f64,
    pub caliber: Caliber,
}

impl Ballistic {
    /// 以 `pitch` 打出，走到水平距离 `along` 时相对轴心的高度和用时。
    fn rise_at(&self, pitch: Angle, along: f64) -> Option<(f64, f64)> {
        let (sin, cos) = sin_cos(pitch);
        let straight = along / cos;
        if straight <= self.reach {
            return Some((sin * straight, 0.0));
        }
        let curve = trajectory(self.caliber);
        let travel = (straight - self.reach) / self.speed;
        let step = curve.partition_point(|p| p[0] < travel);
        let [x1, y1] = *curve.get(step)?;
        let [x0, y0] = curve[step - 1];
        let t = (travel - x0) / (x1 - x0);
        let time = ((step - 1) as f64 + t) / f64::from(STEP_HZ);
        Some((sin * straight + y0 + (y1 - y0) * t, time))
    }

    /// 打到水平距离 `along`、高度差 `rise` 处要的仰角和飞行秒数；够不着为 `None`。
    pub(crate) fn lay(&self, along: f64, rise: f64) -> Option<(Angle, f64)> {
        let spec = self.caliber.spec();
        let (mut low, mut high) = (spec.min_pitch, spec.max_pitch);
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
            flight.step(self.caliber.spec().drag);
            let now = flight.at.from_origin([0.0; 3]);
            if now[1] <= rise && flight.velocity[1] < 0.0 {
                return Some(now[0]);
            }
        }
        None
    }
}
