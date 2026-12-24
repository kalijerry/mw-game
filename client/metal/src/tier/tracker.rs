//! 跨平台帧生成状态、计数与平滑间隔跟踪器。

use std::time::Instant;

use super::{GenerationMode, GenerationState, PresentedCounts};

/// 跨平台帧生成状态、计数与平滑间隔跟踪器。
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct FrameGenTracker {
    enabled: bool,
    mode: GenerationMode,
    limit_hz: Option<u32>,
    state: GenerationState,
    presented: PresentedCounts,
    gaps_ms: Option<[f32; 2]>,
    last_real_at: Option<Instant>,
    real_samples: u32,
    problem: Option<String>,
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
impl FrameGenTracker {
    #[cfg(test)]
    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        self.presented = PresentedCounts::default();
        self.gaps_ms = None;
        self.last_real_at = None;
        self.real_samples = 0;
        self.problem = None;
        self.state = if on && self.mode == GenerationMode::Paused {
            GenerationState::Paused
        } else {
            GenerationState::Starting
        };
    }

    pub(crate) fn remove(&mut self) {
        self.set_enabled(false);
    }

    pub(crate) fn set_problem(&mut self, msg: String) {
        self.enabled = false;
        self.state = GenerationState::Starting;
        self.presented = PresentedCounts::default();
        self.gaps_ms = None;
        self.last_real_at = None;
        self.real_samples = 0;
        self.problem = Some(msg);
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub(crate) fn set_limit(&mut self, limit: Option<u32>) {
        self.limit_hz = limit.filter(|&hz| hz > 0);
    }

    pub(crate) fn set_mode(&mut self, mode: GenerationMode) {
        self.mode = mode;
        if self.enabled {
            if mode == GenerationMode::Paused {
                self.state = GenerationState::Paused;
            } else if self.state == GenerationState::Paused {
                self.state = GenerationState::Starting;
            }
        }
    }

    pub(crate) fn state(&self) -> Option<GenerationState> {
        self.enabled.then_some(self.state)
    }

    pub(crate) fn presented(&self) -> Option<PresentedCounts> {
        self.enabled.then_some(self.presented)
    }

    pub(crate) fn gaps_ms(&self) -> Option<[f32; 2]> {
        self.enabled.then_some(self.gaps_ms).flatten()
    }

    /// 判断本帧是否应编码原生插帧。
    pub(crate) fn should_interpolate(&self) -> bool {
        if !self.enabled {
            return false;
        }
        match self.mode {
            GenerationMode::Paused => false,
            GenerationMode::Always => true,
            GenerationMode::Auto => !self.is_at_refresh_cap(),
        }
    }

    fn is_at_refresh_cap(&self) -> bool {
        let (Some(hz), Some([real_ms, _])) = (self.limit_hz, self.gaps_ms) else {
            return false;
        };
        if self.real_samples < 3 {
            return false;
        }
        real_ms <= (1000.0 / hz as f32) * 1.05
    }

    /// 在一帧提交后更新计数、平滑帧间隔与状态。
    pub(crate) fn record_frame(&mut self, now: Instant, interpolated: bool, has_prev: bool) {
        if !self.enabled {
            return;
        }
        let dt_ms = self.last_real_at.map(|prev| {
            (now.saturating_duration_since(prev).as_secs_f32() * 1000.0).clamp(0.1, 250.0)
        });
        self.last_real_at = Some(now);
        self.presented.real += 1;

        if let Some(ms) = dt_ms {
            self.real_samples = self.real_samples.saturating_add(1);
            let next_real = match self.gaps_ms {
                Some([old_r, _]) => old_r * 0.85 + ms * 0.15,
                None => ms,
            };
            let next_gen = if interpolated {
                next_real * 0.5
            } else {
                next_real
            };
            self.gaps_ms = Some([next_real, next_gen]);
        }

        if interpolated {
            self.presented.generated += 1;
            self.state = GenerationState::Running;
            return;
        }

        self.state = match self.mode {
            GenerationMode::Paused => GenerationState::Paused,
            GenerationMode::Auto if self.is_at_refresh_cap() => GenerationState::Full,
            GenerationMode::Auto if dt_ms.is_some_and(|ms| ms > 50.0) => GenerationState::Slow,
            _ if !has_prev => GenerationState::Starting,
            _ => GenerationState::NoMotion,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tracker_transitions_and_resets_cleanly() {
        let mut tr = FrameGenTracker::default();
        assert_eq!(tr.state(), None);
        assert_eq!(tr.presented(), None);
        assert!(!tr.should_interpolate());

        tr.set_enabled(true);
        assert!(tr.should_interpolate());
        assert_eq!(tr.state(), Some(GenerationState::Starting));

        let t0 = Instant::now();
        tr.record_frame(t0, false, false);
        assert_eq!(tr.state(), Some(GenerationState::Starting));
        assert_eq!(
            tr.presented(),
            Some(PresentedCounts {
                real: 1,
                generated: 0
            })
        );

        tr.record_frame(t0 + Duration::from_millis(16), true, true);
        assert_eq!(tr.state(), Some(GenerationState::Running));
        assert_eq!(
            tr.presented(),
            Some(PresentedCounts {
                real: 2,
                generated: 1
            })
        );
        assert!(tr.gaps_ms().is_some());

        tr.set_mode(GenerationMode::Paused);
        assert!(!tr.should_interpolate());
        assert_eq!(tr.state(), Some(GenerationState::Paused));

        tr.set_problem("gpu lost".into());
        assert!(!tr.is_enabled());
        assert_eq!(tr.problem(), Some("gpu lost"));
        assert_eq!(tr.state(), None);

        tr.remove();
        assert_eq!(tr.problem(), None);
    }

    #[test]
    fn auto_mode_caps_at_refresh_rate_while_always_continues() {
        let mut tr = FrameGenTracker::default();
        tr.set_enabled(true);
        tr.set_limit(Some(60));
        let t0 = Instant::now();
        for i in 0..5 {
            tr.record_frame(t0 + Duration::from_millis(i * 15), true, i > 0);
        }
        assert!(
            !tr.should_interpolate(),
            "Auto 在达到 60Hz 上限时应暂缓插帧"
        );
        tr.record_frame(t0 + Duration::from_millis(75), false, true);
        assert_eq!(tr.state(), Some(GenerationState::Full));

        tr.set_mode(GenerationMode::Always);
        assert!(tr.should_interpolate(), "Always 模式不受刷新率上限限制");
    }
}
