//! 估计下一次真实帧的间隔，并把时间比例换成上一张运动贴图的位移比例。
use super::{Pace, ENOUGH, HITCH};
use std::collections::VecDeque;

/// 连续三个周期的长短间隔分别稳定时，用另一组的均值预报下一次间隔。
fn alternating([a, b, c, d, e, f]: [f64; 6]) -> Option<f64> {
    let group = |x: f64, y: f64, z: f64| {
        let mean = (x + y + z) / 3.;
        (x.max(y).max(z) - x.min(y).min(z) <= 0.1 * mean).then_some(mean)
    };
    let last = group(a, c, e)?;
    let next = group(b, d, f)?;
    let longer = last.max(next);
    (last.min(next) > 0. && (next - last).abs() >= 0.2 * longer).then_some(next)
}

/// 只影响送出时刻和外推长度。开关、重试与屏幕余量仍按原始十帧均值判断。
pub(super) fn period(gaps: &VecDeque<f64>) -> Option<f64> {
    if gaps.len() < ENOUGH {
        return None;
    }
    let mut recent = [0.; 6];
    for (slot, &gap) in recent.iter_mut().zip(gaps.iter().rev()) {
        *slot = gap;
    }
    if gaps.len() >= recent.len() {
        if let Some(next) = alternating(recent) {
            return Some(next);
        }
    }
    // 取偶数个样本，避免短长交替但还没攒够三对时偏向其中一侧。
    // 丢掉一大一小，隔离单次长帧和紧随其后的追赶帧。
    let n = if gaps.len() >= 6 { 6 } else { 4 };
    let last = recent[0];
    recent[..n].sort_unstable_by(f64::total_cmp);
    let trimmed = recent[1..n - 1].iter().sum::<f64>() / (n - 2) as f64;
    // 突然提速时让送出时刻尽快跟上，三张生成帧的末张仍留出约 6% 的余地。
    Some(if last > 0. {
        trimmed.min(1.25 * last)
    } else {
        trimmed
    })
}

impl Pace {
    /// 帧头到帧头的时间对应运动贴图。即使本帧没有分到刷新余量也要记下它。
    /// 离屏由调用者指定时间点，始终保持固定的等分相位。
    pub fn motion_scale(&mut self, seconds: Option<f32>, count: usize) -> f32 {
        let Some(now) = seconds else { return 1. };
        let first = self.scene[0];
        let last = self.scene[ENOUGH - 1];
        self.scene.rotate_left(1);
        self.scene[ENOUGH - 1] = now;
        let Some(next) = self.period else { return 1. };
        if count == 0 || next <= 0. {
            return 1.;
        }

        // 窗口帧头的场景时间和录制时刻之间隔着本帧的编码耗时。
        // 先核对一小段累计时间，停表、调速、长时精度不足时回退到录制间隔。
        let elapsed: f64 = self.gaps.iter().rev().take(ENOUGH).sum();
        let delta = f64::from(now - last);
        let error = (f64::from(now - first) - elapsed).abs();
        let precision = f64::from(now.abs() * f32::EPSILON);
        let precise = delta > 16. * precision && delta < HITCH.as_secs_f64();
        let span = if precise && error <= 0.15 * elapsed {
            if (delta - next).abs() <= precision {
                return 1.;
            }
            delta
        } else {
            self.gaps[self.gaps.len() - 1]
        };
        if span <= 0. {
            return 1.;
        }

        // 所有相位一起收缩，防止逐张截断把后两张重叠在同一个位置。
        // 最后一张最多外推上次运动的 95%，等速时保留原来的等分位置。
        let limit = 0.95 * (count + 1) as f64 / count as f64;
        (next / span).min(limit) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::Pace;
    use std::time::{Duration, Instant};

    struct Flight {
        pace: Pace,
        at: Instant,
        scene_ms: u64,
    }

    impl Flight {
        fn new() -> Self {
            let mut p = Pace::default();
            let at = Instant::now();
            p.arrive(at, true, 3);
            p.motion_scale(Some(0.), 0);
            Self {
                pace: p,
                at,
                scene_ms: 0,
            }
        }

        fn step(&mut self, gap_ms: u64, count: usize) -> f32 {
            self.at += Duration::from_millis(gap_ms);
            self.scene_ms += gap_ms;
            let due = self.pace.arrive(self.at, true, count);
            let seconds = self.scene_ms as f32 / 1000.;
            self.pace.motion_scale(Some(seconds), due)
        }

        fn delay_ms(&self) -> f64 {
            self.pace.half().unwrap().as_secs_f64() * 1000.
        }
    }

    #[test]
    fn one_long_gap_does_not_drag_the_next_ten_frames() {
        let mut f = Flight::new();
        for _ in 0..10 {
            f.step(10, 1);
        }
        // 匀速每毫秒一像素，刚经过 30 毫秒，下一帧仍在 10 毫秒后。
        // 固定半相位会走 15 像素。十帧均值 12、标准差 6，旧等待为 5.2 毫秒。
        let scale = f.step(30, 1);
        assert!((30. * 0.5 * scale - 5.).abs() < 0.001);
        for _ in 0..10 {
            assert!((f.delay_ms() - 4.8).abs() < 0.001);
            assert!((f.step(10, 1) - 1.).abs() < 0.001);
        }
    }

    #[test]
    fn alternating_intervals_pick_the_other_half_of_the_cycle() {
        let mut f = Flight::new();
        for gap in [12, 16, 12, 16, 12, 16] {
            f.step(gap, 1);
        }
        // 两种等待原来都是 6.6 毫秒。现在按下一拍的位置和时间分别对照。
        for _ in 0..4 {
            let scale = f.step(12, 1);
            assert!((f.delay_ms() - 7.8).abs() < 0.001);
            assert!((12. * 0.5 * scale - 8.).abs() < 0.001);
            let scale = f.step(16, 1);
            assert!((f.delay_ms() - 5.8).abs() < 0.001);
            assert!((16. * 0.5 * scale - 6.).abs() < 0.001);
        }
    }

    #[test]
    fn a_short_gap_keeps_three_phases_distinct_and_a_cut_clears_the_period() {
        let mut f = Flight::new();
        for gap in [6, 18, 6, 18, 6, 18] {
            f.step(gap, 3);
        }
        let gain = f.step(6, 3);
        let [a, b, c] = [0.25, 0.5, 0.75].map(|phase| phase * gain);
        assert!(0. < a && a < b && b < c && c < 1.);
        assert!((c - 0.95).abs() < 0.001);
        assert_eq!(f.pace.motion_scale(None, 3), 1.);
        f.pace.arrive(f.at, false, 3);
        f.scene_ms = 0;
        f.pace.motion_scale(Some(0.), 0);
        for _ in 0..3 {
            f.step(14, 3);
            assert!(f.pace.half().is_none());
        }
        assert!((f.step(14, 3) - 1.).abs() < 0.001);
        assert!((f.delay_ms() - 6.8).abs() < 0.001);
    }

    #[test]
    fn use_scene_motion_unless_the_clock_is_unreliable() {
        let scale = |times: [f32; 5]| {
            let mut f = Flight::new();
            // 四个录制间隔总计 40 毫秒。只让最后一帧获得生成份额。
            let mut gain = 1.;
            for (i, scene) in times.into_iter().enumerate() {
                f.at += Duration::from_millis(10);
                f.pace.arrive(f.at, true, 1);
                gain = f.pace.motion_scale(Some(scene), usize::from(i == 4));
            }
            gain
        };
        // 帧头前后差 12 毫秒，最后一次编码少花了 2 毫秒。
        assert!((scale([0., 0.01, 0.02, 0.028, 0.04]) - 10. / 12.).abs() < 0.001);
        for times in [
            [0., 0.01, 0.02, 0.04, 0.04],
            [0., 0.01, 0.02, 0.05, 0.04],
            [0., 0.02, 0.04, 0.06, 0.08],
            [0., 0.01, 0.02, 0.03, f32::NAN],
            [0., 0.01, 0.02, 0.028, 0.04].map(|s| s + 65536.),
        ] {
            assert_eq!(scale(times), 1.);
        }
    }
}
