//! 安卓自动渲染比例的持续负载保护，按已有的 GPU 整帧计时逐档调整。

use mw_graphics::voxel::pack::Tier;
use std::time::{Duration, Instant};

const SCALES: [u8; 3] = [67, 60, 50];
const LAST: usize = SCALES.len() - 1;
/// 时域超分要求输入每边至少 128 像素。
const MIN_DIMENSION: u32 = 128;
/// 真机数据到手前的 GPU 时间预算。用来判断持续负载，不估算帧率或温度。
const BUDGET_MS: f32 = 24.;
const MAX_SAMPLE_GAP: Duration = Duration::from_millis(250);
const WARMUP: Duration = Duration::from_secs(1);
const OVER_BUDGET: Duration = Duration::from_secs(3);
const RECOVERY: Duration = Duration::from_secs(15);
const COOLDOWN: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Eq, PartialEq)]
enum Trend {
    OverBudget,
    Headroom,
}

struct Samples {
    start: Instant,
    fresh: Instant,
    ms: f32,
    trend: Option<(Trend, Instant)>,
}

impl Samples {
    fn new(now: Instant, ms: f32) -> Self {
        Self {
            start: now,
            fresh: now,
            ms,
            trend: None,
        }
    }
}

#[derive(Default)]
pub(super) struct MobileScale {
    shown: Option<([u32; 2], Tier)>,
    level: usize,
    expected: [u32; 2],
    dimension: String,
    samples: Option<Samples>,
    changed: Option<Instant>,
}

impl MobileScale {
    /// 只有自动且能用时域超分时才接管比例。固定比例由调用方照原设置应用。
    pub(super) fn choose(&mut self, size: [u32; 2], tier: Tier, enabled: bool) -> u8 {
        if !enabled
            || scaled(size, SCALES[LAST])
                .iter()
                .any(|&n| n < MIN_DIMENSION)
        {
            *self = Self::default();
            return 100;
        }
        if self.shown != Some((size, tier)) {
            *self = Self {
                shown: Some((size, tier)),
                ..Self::default()
            };
        }
        let scale = SCALES[self.level];
        self.expected = scaled(size, scale);
        scale
    }

    /// 停止积累前台观测，保留当前档和冷却。
    pub(super) fn reset_observation(&mut self) {
        self.samples = None;
    }

    /// 只在实际渲染尺寸匹配且持续收到有效计时时换档。
    pub(super) fn observe(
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
            self.reset_observation();
        }
        let Some(ms) = gpu_ms.filter(|ms| ms.is_finite() && *ms > 0. && render == self.expected)
        else {
            self.reset_observation();
            return false;
        };
        let s = self.samples.get_or_insert_with(|| Samples::new(now, ms));
        // 只读得到最近一次异步回读。同值可能是旧结果，保守地等下一个不同的值。
        if ms == s.ms {
            return false;
        }
        if now.saturating_duration_since(s.fresh) >= MAX_SAMPLE_GAP {
            *s = Samples::new(now, ms);
            return false;
        }
        s.ms = ms;
        s.fresh = now;
        if now.saturating_duration_since(s.start) < WARMUP
            || self
                .changed
                .is_some_and(|at| now.saturating_duration_since(at) < COOLDOWN)
        {
            return false;
        }

        let Some((trend, span)) = trend(self.level, ms) else {
            s.trend = None;
            return false;
        };
        let (_, since) = s
            .trend
            .filter(|(observed, _)| *observed == trend)
            .unwrap_or((trend, now));
        s.trend = Some((trend, since));
        if now.saturating_duration_since(since) < span {
            return false;
        }
        self.level = match trend {
            Trend::OverBudget => self.level + 1,
            Trend::Headroom => self.level - 1,
        };
        self.changed = Some(now);
        self.reset_observation();
        true
    }
}

fn trend(level: usize, ms: f32) -> Option<(Trend, Duration)> {
    if ms > BUDGET_MS && level < LAST {
        return Some((Trend::OverBudget, OVER_BUDGET));
    }
    if level > 0 {
        // 按高一档的像素数估算 GPU 时间，并留出固定开销与波动的余量。
        let ratio = f32::from(SCALES[level]) / f32::from(SCALES[level - 1]);
        if ms <= BUDGET_MS * 0.8 * ratio * ratio {
            return Some((Trend::Headroom, RECOVERY));
        }
    }
    None
}

fn scaled(size: [u32; 2], percent: u8) -> [u32; 2] {
    let scale = f32::from(percent) / 100.;
    size.map(|n| (n as f32 * scale).round() as u32)
}

#[cfg(test)]
mod tests;
