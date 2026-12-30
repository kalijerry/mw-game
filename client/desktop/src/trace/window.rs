//! 帧间墙钟分段。调度与慢帧扣减仍由原有的限帧和遮挡记录负责。

use mw_telemetry::trace::{self, Site, Track};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use winit::event::StartCause;

/// 短小的常见回调无需占用时间线环形缓冲。
const MIN: Duration = Duration::from_millis(1);

/// 只有录制时读时钟，只将耗时达到阈值的回调写到当前线程泳道。
pub(crate) struct Slow {
    name: &'static str,
    start: Option<Instant>,
}

impl Slow {
    pub(crate) fn new(name: &'static str) -> Self {
        Self {
            name,
            start: trace::recording().then(Instant::now),
        }
    }
}

impl Drop for Slow {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            record(self.name, start, Instant::now());
        }
    }
}

pub(crate) fn timed<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    let _span = Slow::new(name);
    f()
}

fn record(name: &'static str, from: Instant, to: Instant) {
    if to.saturating_duration_since(from) >= MIN {
        trace::past(name, from, to);
    }
}

/// 后端报告的等待起点到回调入口。到期只说明时间已过，无法识别实际唤醒源。
pub(crate) fn wake(cause: StartCause, now: Instant) {
    if !trace::recording() {
        return;
    }
    static LATE: Site = Site::new("window.wait.late_ms", file!(), line!());
    let (name, start, deadline) = match cause {
        StartCause::ResumeTimeReached {
            start,
            requested_resume,
        } => ("window.wait.deadline", start, Some(requested_resume)),
        StartCause::WaitCancelled {
            start,
            requested_resume,
        } => {
            let name = if requested_resume.is_some() {
                "window.wait.interrupted"
            } else {
                "window.wait.event"
            };
            (name, start, requested_resume)
        }
        StartCause::Init | StartCause::Poll => return,
    };
    record(name, start, now);
    if let Some(deadline) = deadline {
        let late = now.saturating_duration_since(deadline);
        if late >= MIN {
            trace::plot(&LATE, late.as_secs_f64() * 1_000.);
        }
    }
}

thread_local! {
    // 端到端经过时间与主线程的等待、回调可能重叠，另用一条泳道避免重复归因。
    static REDRAW: RefCell<Track> = const { RefCell::new(Track::new("窗口重画请求")) };
}

/// 自动请求在调用窗口接口之前的录制时钟。
pub(crate) fn request_start() -> Option<u64> {
    trace::recording().then(trace::now_ns)
}

/// 窗口可合并多个重画原因，这里只关联下一次回调或兜底接管。
pub(crate) fn request_end(start: Option<u64>, watchdog: bool) {
    static DELIVERY: Site = Site::new("window.redraw.delivery", file!(), line!());
    static WATCHDOG: Site = Site::new("window.redraw.watchdog", file!(), line!());
    if let Some(start) = start.filter(|_| trace::recording()) {
        let site = if watchdog { &WATCHDOG } else { &DELIVERY };
        let end = trace::now_ns();
        REDRAW.with_borrow_mut(|track| track.push(site, start, end));
    }
}
