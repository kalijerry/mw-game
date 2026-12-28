//! “自动”只调场景。沿用大窗口的起点与原有下限，留一档给短时间内能缓解的负载。

use mw_graphics::voxel::pack::Tier;
use std::time::{Duration, Instant};

const MANY_PIXELS: u64 = 6_000_000;
const SCALES: [u8; 3] = [100, 80, 67];
/// 沿用自动比例的显卡预算，不拿它换算实际帧率。
const BUDGET_MS: f32 = 12.;
const LAST: usize = SCALES.len() - 1;
const DOWN: u16 = 32;
const UP: u16 = 120;

/// 同一实际绘制尺寸下的观测。窗口停顿或时域管线切换后重新预热。
struct Samples {
    start: Instant,
    fresh: Instant,
    last_ms: f32,
    warm: u8,
    slow: u16,
    fast: u16,
    peak: f32,
}

#[derive(Default)]
pub(super) struct AutoScale {
    shown: Option<([u32; 2], Tier)>,
    level: usize,
    expected: [u32; 2],
    dimension: String,
    samples: Option<Samples>,
    /// 升一档后很快又被迫降回时，等原场景真的变轻再试这一档。
    raised: Option<(Instant, f32)>,
    retry: [Option<(Instant, f32)>; LAST],
}

fn scaled(size: [u32; 2], percent: u8) -> [u32; 2] {
    let scale = f32::from(percent) / 100.;
    size.map(|v| (v as f32 * scale).round() as u32)
}

impl AutoScale {
    /// 只在自动且超分可用时保留判断。最小一档也要够时域管线的 128 像素。
    pub fn choose(&mut self, size: [u32; 2], tier: Tier, enabled: bool) -> u8 {
        if !enabled || !tier.layered() || scaled(size, SCALES[LAST]).iter().any(|&v| v < 128) {
            *self = Self::default();
            return 100;
        }
        if self.shown != Some((size, tier)) {
            let many = size.map(u64::from).iter().product::<u64>() > MANY_PIXELS;
            *self = Self {
                shown: Some((size, tier)),
                level: if many { LAST } else { 0 },
                ..Self::default()
            };
        }
        let scale = SCALES[self.level];
        self.expected = scaled(size, scale);
        scale
    }

    /// 只在需要应用新比例时返回真。渲染器会延后换贴图，期间不能把旧尺寸的计时算进来。
    pub fn observe(
        &mut self,
        now: Instant,
        render: [u32; 2],
        dimension: &str,
        gpu_ms: Option<f32>,
    ) -> bool {
        if self.shown.is_none() {
            return false;
        }
        if self.dimension != dimension {
            dimension.clone_into(&mut self.dimension);
            self.samples = None;
            self.raised = None;
            self.retry.fill(None);
        }
        let Some(ms) = gpu_ms.filter(|&ms| ms > 0. && ms < 100. && render == self.expected) else {
            self.samples = None;
            return false;
        };
        let s = self.samples.get_or_insert_with(|| Samples::new(now, ms));
        // 宿主只提供最近一次异步回读，没有序号。相同读数宁可少算，不能反复投票。
        if ms == s.last_ms {
            return false;
        }
        if now.saturating_duration_since(s.fresh) >= Duration::from_millis(250) {
            *s = Samples::new(now, ms);
            return false;
        }
        s.last_ms = ms;
        s.fresh = now;
        let age = now.saturating_duration_since(s.start);
        s.warm = s.warm.saturating_sub(1);
        if s.warm > 0 || age < Duration::from_millis(600) {
            return false;
        }

        let level = self.level;
        if level < LAST && vote(&mut s.slow, ms > BUDGET_MS) >= DOWN {
            if let Some((at, peak)) = self.raised.take() {
                if now.duration_since(at) < Duration::from_secs(6) {
                    self.retry[level] = Some((now, peak * 0.85));
                }
            }
            self.level += 1;
        } else if level > 0 {
            // 按下一档像素数预留余量。固定开销不随比例变，这里宁可慢一点恢复。
            let ratio = f32::from(SCALES[level]) / f32::from(SCALES[level - 1]);
            // 转头也可能恰好落在回退窗口里，不能因此永久锁住清晰度。
            let limit = self.retry[level - 1]
                .filter(|(at, _)| now.duration_since(*at) < Duration::from_secs(45))
                .map_or(BUDGET_MS * 0.95 * ratio * ratio, |(_, ms)| ms);
            let spare = ms <= limit;
            if vote(&mut s.fast, spare) == 0 {
                s.peak = 0.;
            } else if spare {
                s.peak = s.peak.max(ms);
            }
            if !spare || s.fast < UP || age < Duration::from_secs(3) {
                return false;
            }
            self.level -= 1;
            self.retry[self.level] = None;
            self.raised = Some((now, s.peak));
        } else {
            return false;
        }
        self.samples = None;
        true
    }
}

impl Samples {
    fn new(now: Instant, ms: f32) -> Self {
        Self {
            start: now,
            fresh: now,
            last_ms: ms,
            warm: 8,
            slow: 0,
            fast: 0,
            peak: 0.,
        }
    }
}

/// 零星尖峰不足以抵消持续趋势，临界线两边等量交替也不会积累。
fn vote(count: &mut u16, yes: bool) -> u16 {
    *count = if yes {
        count.saturating_add(1).min(UP)
    } else {
        count.saturating_sub(2)
    };
    *count
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: [u32; 2] = [1920, 1080];
    const UHD: [u32; 2] = [3840, 2160];

    struct Run {
        auto: AutoScale,
        now: Instant,
        changes: Vec<u8>,
    }

    impl Run {
        fn new() -> Self {
            let mut auto = AutoScale::default();
            assert_eq!(auto.choose(HD, Tier::High, true), 100);
            Self {
                auto,
                now: Instant::now(),
                changes: Vec::new(),
            }
        }

        fn frame(&mut self, render: [u32; 2], dim: &str, ms: Option<f32>) {
            self.now += Duration::from_millis(20);
            if self.auto.observe(self.now, render, dim, ms) {
                self.changes.push(self.auto.choose(HD, Tier::High, true));
            }
        }

        fn run(&mut self, n: usize, ms: f32) {
            for i in 0..n {
                let render = self.auto.expected;
                self.frame(render, "a", Some(ms + (i % 2) as f32 * 0.01));
            }
        }
    }

    #[test]
    fn settings_and_window_changes_do_not_carry_votes() {
        let mut r = Run::new();
        r.run(60, 18.);
        assert_eq!(r.auto.choose(HD, Tier::High, false), 100);
        r.run(300, 18.);
        assert_eq!(r.auto.choose(HD, Tier::High, true), 100);
        r.run(30, 18.);
        assert!(r.changes.is_empty());
        assert_eq!(r.auto.choose(UHD, Tier::Top, true), 67);
        assert_eq!(r.auto.choose(UHD, Tier::High, false), 100);
        assert_eq!(r.auto.choose(UHD, Tier::Baseline, true), 100);
        r.run(300, 18.);
        assert!(r.changes.is_empty());
        assert_eq!(r.auto.choose([160, 160], Tier::High, true), 100);
        r.run(300, 18.);
        assert!(r.changes.is_empty());
    }

    #[test]
    fn waits_for_render_then_recovers_one_step_at_a_time() {
        let mut r = Run::new();
        r.run(70, 18.);
        assert_eq!(r.changes, [80]);
        for i in 0..250 {
            r.frame(HD, "a", Some(18. + (i % 2) as f32));
        }
        assert_eq!(r.changes, [80]);
        r.run(300, 18.);
        r.run(200, 10.);
        assert_eq!(r.changes, [80, 67]);
        r.run(400, 5.);
        assert_eq!(r.changes, [80, 67, 80, 100]);
    }

    #[test]
    fn ignores_loading_spikes_stale_readings_and_interrupted_runs() {
        let mut r = Run::new();
        r.run(24, 45.);
        for _ in 0..500 {
            r.frame(HD, "a", Some(18.));
        }
        for ms in [
            None,
            Some(0.),
            Some(-1.),
            Some(f32::NAN),
            Some(f32::INFINITY),
            Some(150.),
        ] {
            r.run(58, 20.);
            r.frame(HD, "a", ms);
        }
        r.run(58, 20.);
        r.now += Duration::from_secs(2);
        r.run(58, 20.);
        r.frame(HD, "b", Some(20.));
        r.run(58, 20.);
        for _ in 0..300 {
            r.frame(HD, "a", Some(11.9));
            r.frame(HD, "a", Some(12.1));
        }
        assert!(r.changes.is_empty());
    }

    #[test]
    fn a_failed_promotion_waits_for_lighter_work() {
        let mut r = Run::new();
        for i in 0..1200 {
            let render = r.auto.expected;
            let ms = if render == HD { 18. } else { 6. };
            r.frame(render, "a", Some(ms + (i % 2) as f32 * 0.01));
        }
        assert_eq!(r.changes, [80, 100, 80]);
        r.run(1500, 6.);
        assert_eq!(r.changes, [80, 100, 80, 100]);
    }
}
