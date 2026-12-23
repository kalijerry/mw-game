//! 渲染比例停稳了再换：拖滑块时一路上的每一档都重建整套贴图，显存会成倍往上涨。
use std::time::{Duration, Instant};

/// 比例这么久没再变才算停手。
const PAUSE: Duration = Duration::from_millis(200);

/// 正在用的比例，和玩家刚选、还没换上的比例。
#[derive(Default)]
pub(super) struct Settle {
    /// 还没画过第一帧时为空，第一帧直接用玩家选的。
    used: Option<f32>,
    wanted: Option<(f32, Instant)>,
}

impl Settle {
    /// 现在画面用的比例。
    pub fn used(&self) -> f32 {
        self.used.unwrap_or(1.)
    }

    /// 每帧调用一次，返回这一帧该用的比例。`at_once` 供离屏渲染使用：不等，结果才可重复。
    pub fn step(&mut self, scale: f32, now: Instant, at_once: bool) -> f32 {
        if at_once || self.used.is_none_or(|used| used == scale) {
            self.used = Some(scale);
            self.wanted = None;
            return scale;
        }
        match self.wanted {
            Some((wanted, since)) if wanted == scale => {
                if now.duration_since(since) >= PAUSE {
                    self.used = Some(scale);
                    self.wanted = None;
                }
            }
            _ => self.wanted = Some((scale, now)),
        }
        self.used()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scale_the_drag_stops_at_is_used() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut s = Settle::default();
        assert_eq!(s.step(0.65, start, false), 0.65, "第一帧不等");
        let drag = [0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.];
        for (k, scale) in (0..).zip(drag) {
            assert_eq!(s.step(scale, at(k * 100), false), 0.65);
        }
        assert_eq!(s.step(1., at(700), false), 0.65, "刚停下");
        assert_eq!(s.step(1., at(800), false), 1.);
        assert_eq!(s.used(), 1.);
    }

    #[test]
    fn dragging_away_and_back_changes_nothing() {
        let start = Instant::now();
        let mut s = Settle::default();
        s.step(1., start, false);
        assert_eq!(s.step(0.5, start, false), 1.);
        assert_eq!(s.step(1., start + PAUSE, false), 1.);
        assert_eq!(s.step(0.5, start + PAUSE * 2, false), 1., "重新计时");
    }

    #[test]
    fn offscreen_frames_never_wait() {
        let mut s = Settle::default();
        s.step(1., Instant::now(), true);
        assert_eq!(s.step(0.5, Instant::now(), true), 0.5);
    }
}
