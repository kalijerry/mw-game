//! 只用上一批已送出的时刻修正小幅迟到，不把一次长停顿传给下一批。
use std::time::{Duration, Instant};

/// 呈现和唤醒的补偿上限，还要受单个相位间隔的四分之一约束。
const MAX_LEAD: Duration = Duration::from_millis(1);

pub(super) struct Schedule {
    real: Instant,
    step: Duration,
    phases: u32,
    lead: Duration,
}

pub(super) struct Delivered {
    plan: Schedule,
    first: Instant,
    pub(super) last: Instant,
}

impl Schedule {
    /// 从真实帧调用呈现返回开始测量，和生成帧送出采用相同的时钟。
    pub(super) fn new(
        real: Instant,
        step: Duration,
        phases: usize,
        last: Option<&Delivered>,
    ) -> Self {
        let mut plan = Self {
            real,
            step,
            phases: phases as u32,
            lead: Duration::ZERO,
        };
        if let Some(last) = last {
            plan.lead = last.correction(&plan);
        }
        plan
    }

    /// 从同一个真实帧送出时刻排程。等待显卡回调和获取窗口贴图已消耗的时间不重复等。
    pub(super) fn due(&self, after: Duration) -> Instant {
        self.real + after.saturating_sub(self.lead)
    }

    /// 首张必须等到真实帧完成，完成回调迟到则立即送出。
    pub(super) fn first_due(&self, ready: Instant) -> Instant {
        self.due(self.step).max(ready)
    }

    /// 只检查尚未铺图的后续相位。上一张迟到挤掉了半个间隔，或目标已过半个间隔，
    /// 就跳过这一张。较新的相位仍按原时间轴尝试，不能连发补齐旧帧。
    pub(super) fn useful(&self, due: Instant, sent: Instant, now: Instant) -> bool {
        let half = self.step / 2;
        !half.is_zero() && due >= sent + half && now < due + half
    }

    pub(super) fn finish(self, first: Instant, last: Instant) -> Delivered {
        Delivered {
            plan: self,
            first,
            last,
        }
    }
}

impl Delivered {
    /// 上一张生成帧相对两次真实帧间理想等分点的迟到量。加回上一批已经抵消的部分，
    /// 仅在相位数、帧间隔都相近时取四分之一权重，且只允许提前，不能压后真实帧。
    fn correction(&self, next: &Schedule) -> Duration {
        let old = &self.plan;
        let ideal = next.real.saturating_duration_since(old.real) / (old.phases + 1);
        let tolerance = old.step / 4;
        if old.phases != next.phases
            || ideal.abs_diff(old.step) > tolerance
            || next.step.abs_diff(old.step) > tolerance
        {
            return Duration::ZERO;
        }
        let cap = MAX_LEAD.min(next.step / 4);
        let actual = self.first.saturating_duration_since(old.real);
        let late = (actual + old.lead).saturating_sub(ideal);
        ((old.lead * 3 + late.min(cap)) / 4).min(cap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn us(micros: u64) -> Duration {
        Duration::from_micros(micros)
    }

    #[test]
    fn completion_wait_and_phase_wait_overlap() {
        let real = Instant::now();
        let schedule = Schedule::new(real, us(5800), 1, None);
        assert_eq!(schedule.first_due(real + us(3500)), real + us(5800));
        assert_eq!(schedule.first_due(real + us(8100)), real + us(8100));
    }

    #[test]
    fn repeated_wake_delays_converge_without_pushing_real_frames_back() {
        // 每 12 毫秒一张真实帧，两段各应是 6 毫秒。原计划提前 200 微秒。
        // 施加相同的晚醒序列，分别统计未经反馈与反馈后两个间隔的最大偏差和平方和。
        let start = Instant::now();
        let (mut peak, mut square) = ([0; 2], [0; 2]);
        let mut last = None;
        for n in 0..80 {
            let real = start + us(12_000) * n;
            let late = us([750, 850, 950, 850][n as usize % 4]);
            let plan = Schedule::new(real, us(5800), 1, last.as_ref());
            let due = plan.first_due(real);
            let original = real + us(5800);
            assert!(due <= original);
            let first = due + late;
            last = Some(plan.finish(first, first));
            if n < 16 {
                continue;
            }
            for (i, sent) in [original + late, first].into_iter().enumerate() {
                let forward = sent - real;
                for gap in [forward, us(12_000) - forward] {
                    let error = gap.abs_diff(us(6000)).as_nanos();
                    peak[i] = peak[i].max(error);
                    square[i] += error * error;
                }
            }
        }
        assert_eq!(peak[0], 750_000);
        assert!(peak[1] < 150_000, "{peak:?}");
        assert!(square[1] * 36 < square[0], "{square:?}");
    }

    #[test]
    fn skip_stale_phases_but_keep_the_next_timely_one() {
        let real = Instant::now();
        let plan = Schedule::new(real, us(3000), 3, None);
        let first = real + us(5000);
        let second = plan.due(us(6000));
        let third = plan.due(us(9000));
        assert!(!plan.useful(second, first, first));
        assert!(plan.useful(third, first, first));
        assert!(plan.useful(third, first, third + us(1499)));
        assert!(!plan.useful(third, first, third + us(1500)));
        assert!(!Schedule::new(real, Duration::ZERO, 2, None).useful(real, real, real));
    }

    #[test]
    fn feedback_is_bounded_and_does_not_cross_a_cut_or_a_cadence_change() {
        let real = Instant::now();
        let plan = Schedule::new(real, us(3000), 3, None);
        let last = plan.finish(real + us(9000), real + us(9000));
        let now = real + us(12_000);
        let steady = Schedule::new(now, us(3000), 3, Some(&last));
        assert_eq!(steady.lead, us(750) / 4);
        for reset in [
            Schedule::new(now, us(3000), 3, None),
            Schedule::new(now, us(3000), 2, Some(&last)),
            Schedule::new(now, us(4500), 3, Some(&last)),
            Schedule::new(now + us(100_000), us(3000), 3, Some(&last)),
        ] {
            assert_eq!(reset.lead, Duration::ZERO);
        }
    }
}
