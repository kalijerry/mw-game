//! 重画链兜底：窗口看得见却迟迟等不到重画请求时，由事件循环自己接着画。
//!
//! 每一帧画完才申请下一帧。系统一旦弄丢一次申请，画面和游戏就一起停住，
//! 直到别的动作（比如拖标题栏）逼系统重画。Windows 上真机录到过。

use super::{shell::App, Instant};
use std::time::Duration;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

/// 正常情况下画完到下一次重画请求不到 1 毫秒，超过这么久就当作丢了。
const LOST: Duration = Duration::from_millis(100);
/// 接手期间两帧之间至少隔这么久，画不出东西时也不空转。帧率仍由 `Pacer` 管。
const DRIVE: Duration = Duration::from_millis(4);

#[derive(Default)]
pub(super) struct RedrawWatch {
    /// 上一次处理完重画的时刻。
    drawn: Option<Instant>,
    /// 系统的请求丢了，正在自己画。
    driving: bool,
}

/// [`RedrawWatch::check`] 的结论。
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// 还不用管，最晚到这时再来看。
    Wait(Instant),
    /// 现在画一帧。`lost` 只在刚发现丢失时给出停了多久。
    Draw { lost: Option<Duration> },
}

impl RedrawWatch {
    /// 系统送来了重画请求。
    fn delivered(&mut self) {
        self.driving = false;
    }

    fn drawn(&mut self, now: Instant) {
        self.drawn = Some(now);
    }

    /// 窗口看不见时不画，恢复后从头计时。
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn check(&mut self, now: Instant) -> Verdict {
        let last = *self.drawn.get_or_insert(now);
        let due = last + if self.driving { DRIVE } else { LOST };
        if now < due {
            return Verdict::Wait(due);
        }
        let lost = (!self.driving).then(|| now - last);
        self.driving = true;
        Verdict::Draw { lost }
    }
}

impl App {
    /// 系统送来一个窗口事件。
    pub(super) fn deliver(&mut self, events: &ActiveEventLoop, event: WindowEvent) {
        let redraw = matches!(event, WindowEvent::RedrawRequested);
        if redraw {
            self.redraw.delivered();
        }
        self.handle_window_event(events, event);
        if redraw {
            self.redraw.drawn(Instant::now());
        }
    }

    /// 睡眠前调用：该接手就画一帧。返回最晚该醒来的时刻，窗口看不见时不用醒。
    pub(super) fn watch_redraw(
        &mut self,
        events: &ActiveEventLoop,
        visible: bool,
    ) -> Option<Instant> {
        // 只在 Windows 上见过；别的系统不给看不见的窗口送重画，自己画可能卡在取帧上。
        if !cfg!(windows) || !visible {
            self.redraw.reset();
            return None;
        }
        let now = Instant::now();
        match self.redraw.check(now) {
            Verdict::Wait(until) => Some(until),
            Verdict::Draw { lost } => {
                if let Some(lost) = lost {
                    // 记进时间线和日志，下次能从录制里认出来。
                    mw_telemetry::trace::past("redraw.lost", now - lost, now);
                    let note = format!("重画请求丢失 {} 毫秒，已自行续画", lost.as_millis());
                    crate::diag::log(mw_telemetry::Level::Warn, "redraw", &note);
                }
                self.handle_window_event(events, WindowEvent::RedrawRequested);
                self.redraw.drawn(Instant::now());
                // 同时再向系统要一次，送到了就交还给它。
                if let Some((_, window)) = self.pacer() {
                    window.request_redraw();
                }
                Some(Instant::now() + DRIVE)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_over_only_after_the_request_is_lost_and_hands_back() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut watch = RedrawWatch::default();
        watch.drawn(at(0));
        assert_eq!(watch.check(at(50)), Verdict::Wait(at(100)));
        assert_eq!(
            watch.check(at(130)),
            Verdict::Draw {
                lost: Some(Duration::from_millis(130))
            }
        );
        watch.drawn(at(131));
        assert_eq!(watch.check(at(132)), Verdict::Wait(at(135)));
        assert_eq!(watch.check(at(135)), Verdict::Draw { lost: None });
        watch.delivered();
        watch.drawn(at(136));
        assert_eq!(watch.check(at(140)), Verdict::Wait(at(236)));
    }

    #[test]
    fn hidden_time_does_not_count_as_lost() {
        let start = Instant::now();
        let mut watch = RedrawWatch::default();
        watch.drawn(start);
        watch.reset();
        let back = start + Duration::from_secs(60);
        assert_eq!(watch.check(back), Verdict::Wait(back + LOST));
    }
}
