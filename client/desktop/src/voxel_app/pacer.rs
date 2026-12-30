//! 窗口的出帧截止时刻和隐藏时的模拟节拍。

use std::time::{Duration, Instant};
use winit::{event::WindowEvent, window::Window};

/// 失去焦点时的画面帧率，也是看不见窗口时推进模拟的节奏。
pub(crate) const BACKGROUND_FPS: u32 = 30;

/// 后台节拍落后时两拍之间的最短间隔。
const BREATHER: Duration = Duration::from_millis(5);
/// 帧没有画完时，只推迟自动申请重画，仍接收系统或工作线程发来的重画。
const RETRY: Duration = Duration::from_millis(16);

enum Attempt {
    None,
    Started,
    RetryAt(Instant),
}

struct VisibleFrame {
    started: Instant,
    next: Instant,
    user_cap: u32,
    effective_cap: u32,
}

pub(crate) struct Pacer {
    frame: Option<VisibleFrame>,
    attempt: Attempt,
    /// 本帧沿用的上一截止时刻和上限，避免小幅唤醒延迟累积。
    phase: Option<(Instant, u32)>,
    next_tick: Instant,
    waiting: Option<(Instant, Instant)>,
    waited: Duration,
    focused: bool,
    occluded: bool,
    hidden: bool,
    /// 失焦时也按前台节奏走。
    awake: bool,
}

impl Pacer {
    /// 只有收到失焦事件才降帧：没有窗口管理器时系统可能从不报告焦点。
    pub(crate) fn new() -> Self {
        Self {
            frame: None,
            attempt: Attempt::None,
            phase: None,
            next_tick: Instant::now(),
            waiting: None,
            waited: Duration::ZERO,
            focused: true,
            occluded: false,
            hidden: false,
            awake: false,
        }
    }

    /// 记下焦点和遮挡变化。
    pub(crate) fn on_event(&mut self, event: &WindowEvent) {
        match *event {
            WindowEvent::Focused(focused) => self.focused = focused,
            WindowEvent::Occluded(occluded) => self.occluded = occluded,
            _ => {}
        }
    }

    /// 调试器开着时失焦不降帧。
    pub(crate) fn stay_awake(&mut self, awake: bool) {
        self.awake = awake;
    }

    fn foreground(&self) -> bool {
        self.focused || self.awake
    }

    /// 重新判断窗口是否看不见，刚恢复时返回真。
    pub(crate) fn refresh(&mut self, window: &Window) -> bool {
        let size = window.inner_size();
        // 查询是否最小化在部分系统上要往返一次，只在失焦时问。
        let hidden = self.occluded
            || size.width == 0
            || size.height == 0
            || (!self.focused && window.is_minimized() == Some(true));
        self.set_hidden(hidden, Instant::now())
    }

    fn set_hidden(&mut self, hidden: bool, now: Instant) -> bool {
        if self.hidden == hidden {
            return false;
        }
        self.hidden = hidden;
        self.reset_frame();
        self.next_tick = now;
        !hidden
    }

    /// 窗口最小化或被系统告知完全看不见：不画，只推进模拟。
    pub(crate) fn hidden(&self) -> bool {
        self.hidden
    }

    /// 可见时仍需周期检查（失焦时系统未必发尺寸事件）。
    pub(crate) fn background(&self) -> bool {
        self.hidden || !self.foreground()
    }

    pub(super) fn needs_refresh(&self) -> bool {
        self.background() || self.frame.is_none()
    }

    pub(super) fn reset_frame(&mut self) {
        self.frame = None;
        self.attempt = Attempt::None;
        self.phase = None;
        self.waiting = None;
        self.waited = Duration::ZERO;
    }

    fn frame_deadline(&self) -> Option<(Instant, u32)> {
        let frame = self.frame.as_ref()?;
        let cap = effective_cap(frame.user_cap, self.foreground());
        if cap == 0 {
            return None;
        }
        // 焦点改变时立即按新的上限排下一帧。
        let next = if cap == frame.effective_cap {
            frame.next
        } else {
            frame.started + interval(cap)
        };
        Some((next, cap))
    }

    /// 只在下一帧尚未到期时返回需要等待的时刻。
    pub(super) fn frame_wait(&self, now: Instant) -> Option<Instant> {
        self.frame_deadline()
            .map(|(at, _)| at)
            .filter(|&at| at > now)
    }

    /// 系统也可能在截止前送来重画事件，必须继续等待原来的截止。
    pub(super) fn begin_frame(&mut self, now: Instant) -> bool {
        if self.hidden || self.frame_wait(now).is_some() {
            return false;
        }
        if self.frame.is_some() {
            self.phase = self.frame_deadline();
            self.frame = None;
        }
        // 系统提前送来重画时，保留原本的自动重试时刻。
        if !matches!(self.attempt, Attempt::RetryAt(at) if at > now) {
            self.attempt = Attempt::Started;
        }
        true
    }

    /// 返回下次自动申请重画的时刻。未完成帧的重试间隔不计入限帧等待。
    pub(super) fn redraw_wait(&mut self, now: Instant) -> Option<Instant> {
        if matches!(self.attempt, Attempt::Started) {
            self.attempt = Attempt::RetryAt(now + RETRY);
        }
        match self.attempt {
            Attempt::RetryAt(at) if at > now => Some(at),
            _ => self.frame_wait(now),
        }
    }

    /// 画完真实帧后记录下一帧时刻，交给事件循环等。`user_cap` 为零表示不限。
    pub(super) fn finish_frame(&mut self, started: Instant, finished: Instant, user_cap: u32) {
        let cap = effective_cap(user_cap, self.foreground());
        let phase = self.phase.take();
        self.attempt = Attempt::None;
        let next = if cap == 0 {
            finished
        } else {
            let step = interval(cap);
            let anchor = phase
                .filter(|&(at, previous_cap)| {
                    cap == previous_cap && started.saturating_duration_since(at) < step
                })
                .map_or(started, |(at, _)| at);
            (anchor + step).max(finished)
        };
        self.frame = Some(VisibleFrame {
            started,
            next,
            user_cap,
            effective_cap: cap,
        });
    }

    /// 在事件循环真正等待前记下可用于限帧的时间。
    pub(super) fn start_wait(&mut self, now: Instant) {
        self.waiting = self.frame_wait(now).map(|deadline| (now, deadline));
    }

    /// 提前唤醒只记这次实际等过的时间。晚于截止的延迟不计入限帧。
    pub(super) fn finish_wait(
        &mut self,
        started: Option<Instant>,
        now: Instant,
    ) -> Option<(Instant, Instant)> {
        let (at, deadline) = self.waiting.take()?;
        let start = started?.max(at);
        let end = deadline.min(now);
        if start >= end {
            return None;
        }
        self.waited += end - start;
        Some((start, end))
    }

    pub(super) fn take_waited(&mut self) -> Duration {
        std::mem::take(&mut self.waited)
    }

    /// 看不见时的模拟节拍：到点返回真并排下一拍。
    pub(crate) fn tick_due(&mut self, now: Instant) -> bool {
        if now < self.next_tick {
            return false;
        }
        let step = interval(BACKGROUND_FPS);
        // 单拍超时也留一点空档，不背靠背占满一个核心。
        self.next_tick = (self.next_tick + step).max(now + BREATHER);
        true
    }

    /// 下一拍的时刻。
    pub(crate) fn next_tick(&self) -> Instant {
        self.next_tick
    }
}

fn interval(fps: u32) -> Duration {
    Duration::from_secs_f64(1. / f64::from(fps))
}

fn effective_cap(user: u32, focused: bool) -> u32 {
    match (focused, user) {
        (true, cap) => cap,
        (false, 0) => BACKGROUND_FPS,
        (false, cap) => cap.min(BACKGROUND_FPS),
    }
}

#[cfg(test)]
mod tests;
