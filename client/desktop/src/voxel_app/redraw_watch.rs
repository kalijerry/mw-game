//! 出帧截止时申请重画，Windows 丢失请求时由事件循环接着画。

use super::{shell::App, Instant};
use crate::trace::window as timing;
use std::time::Duration;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

/// 发出请求后超过这么久还没收到重画，就当作丢了。
const LOST: Duration = Duration::from_millis(100);
/// 接手期间两帧之间至少隔这么久。帧率上限仍由 `Pacer` 管。
const DRIVE: Duration = Duration::from_millis(4);

#[derive(Default)]
pub(super) struct RedrawWatch {
    requested: Option<Instant>,
    recorded_request: Option<u64>,
    driving: bool,
}

impl RedrawWatch {
    /// 到了出帧时刻，只发一次请求，等系统送达。
    fn request(&mut self, now: Instant) -> bool {
        if self.requested.is_some() {
            return false;
        }
        self.requested = Some(now);
        self.recorded_request = timing::request_start();
        true
    }

    fn delivered(&mut self) {
        timing::request_end(self.recorded_request.take(), false);
        self.reset();
    }

    fn deadline(&self) -> Option<Instant> {
        let timeout = if self.driving { DRIVE } else { LOST };
        self.requested.map(|start| start + timeout)
    }

    fn take_over(&mut self) -> Option<Instant> {
        timing::request_end(self.recorded_request.take(), true);
        let start = self.requested.take();
        (!std::mem::replace(&mut self.driving, true))
            .then_some(start)
            .flatten()
    }

    /// 限帧等待期间没有应当送达的重画请求。
    fn defer(&mut self) {
        self.requested = None;
        self.recorded_request = None;
    }

    /// 系统送达重画，或窗口变得看不见：清掉旧请求。
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// 系统送来一个窗口事件。
    pub(super) fn deliver(&mut self, events: &ActiveEventLoop, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw.delivered();
        }
        self.handle_window_event(events, event);
    }

    /// 先等限帧截止，到了才申请重画并开始检查请求是否送达。
    fn queue_redraw(&mut self, now: Instant) -> Option<Instant> {
        let (pacer, _) = self.pacer()?;
        if pacer.hidden() {
            self.redraw.reset();
            return None;
        }
        if let Some(deadline) = pacer.redraw_wait(now) {
            self.redraw.defer();
            return Some(deadline);
        }
        if self.redraw.request(now) {
            mw_telemetry::trace::zone!("window.redraw.request");
            self.pacer()?.1.request_redraw();
        }
        // 只在 Windows 上见过丢失请求。别的平台自己画遮挡的窗口可能卡在取帧上。
        if cfg!(windows) {
            self.redraw.deadline()
        } else {
            None
        }
    }

    /// 睡眠前安排重画，Windows 上的请求丢失时接手并排下一帧。
    pub(super) fn watch_redraw(&mut self, events: &ActiveEventLoop) -> Option<Instant> {
        let now = Instant::now();
        let until = self.queue_redraw(now)?;
        if now < until {
            return Some(until);
        }
        if let Some(start) = self.redraw.take_over() {
            mw_telemetry::trace::past("redraw.lost", start, now);
            let note = format!(
                "发出请求后 {} 毫秒未收到重画，已自行续画",
                (now - start).as_millis()
            );
            timing::timed("window.redraw.watchdog_log", || {
                crate::diag::log(mw_telemetry::Level::Warn, "redraw", &note);
            });
        }
        self.handle_window_event(events, WindowEvent::RedrawRequested);
        self.queue_redraw(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_only_one_pending_request_and_retries_after_takeover() {
        let start = Instant::now();
        let mut watch = RedrawWatch::default();
        assert!(watch.request(start));
        assert!(!watch.request(start + LOST / 2));
        assert_eq!(watch.deadline(), Some(start + LOST));
        assert_eq!(watch.take_over(), Some(start));
        assert!(watch.request(start + LOST));
        assert_eq!(watch.deadline(), Some(start + LOST + DRIVE));
        assert_eq!(watch.take_over(), None);
        watch.reset();
        assert_eq!(watch.deadline(), None);
        assert!(watch.request(start));
        assert_eq!(watch.deadline(), Some(start + LOST));
    }

    #[test]
    fn a_request_timestamp_is_never_reused_after_delivery_timeout_or_cancellation() {
        let now = Instant::now();
        let mut watch = RedrawWatch::default();
        for finish in [
            RedrawWatch::delivered,
            RedrawWatch::defer,
            RedrawWatch::reset,
        ] {
            assert!(watch.request(now));
            watch.recorded_request = Some(42);
            assert!(!watch.request(now + DRIVE));
            assert_eq!(watch.recorded_request, Some(42));
            finish(&mut watch);
            assert!(watch.recorded_request.is_none());
            assert!(watch.deadline().is_none());
        }
        assert!(watch.request(now));
        watch.recorded_request = Some(43);
        assert_eq!(watch.take_over(), Some(now));
        assert!(watch.recorded_request.is_none());
    }

    #[test]
    fn a_frame_interval_longer_than_the_watchdog_starts_no_loss_timer() {
        let start = Instant::now();
        let mut watch = RedrawWatch::default();
        assert!(watch.request(start));
        watch.defer();
        assert_eq!(watch.deadline(), None);
        let scheduled = start + Duration::from_millis(250);
        assert!(watch.request(scheduled));
        assert_eq!(watch.deadline(), Some(scheduled + LOST));
    }
}
