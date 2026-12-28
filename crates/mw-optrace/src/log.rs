//! 固定大小的环形记录器。

use crate::{Event, ServerOp};

/// 是否编进了记录功能。
pub const AVAILABLE: bool = cfg!(feature = "record");
/// 默认留多少条事件（约五百次操作）。
pub const DEFAULT_CAPACITY: usize = 4096;
/// 按键时刻在这么久以内才算这次操作的；按住连发和挖掘完成不算。
pub const PRESS_FRESH_US: u64 = 250_000;

/// 产生操作的键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// 攻击键。
    Primary = 0,
    /// 使用键。
    Secondary = 1,
}

#[cfg(feature = "record")]
mod imp {
    use super::{Button, PRESS_FRESH_US};
    use crate::{Event, ServerOp};
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Mutex;
    use std::time::Instant;

    pub(super) struct Inner {
        capacity: usize,
        enabled: AtomicBool,
        start: Instant,
        start_unix_ms: u64,
        next_ev: AtomicU64,
        /// 各键最近一次按下的微秒时刻加 1，0 表示没有。
        pressed: [AtomicU64; 2],
        ring: Mutex<VecDeque<Event>>,
        server: Mutex<VecDeque<ServerOp>>,
    }

    impl Inner {
        pub(super) fn new(capacity: usize) -> Self {
            Self {
                capacity: capacity.max(1),
                enabled: AtomicBool::new(true),
                start: Instant::now(),
                start_unix_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64),
                next_ev: AtomicU64::new(1),
                pressed: Default::default(),
                ring: Mutex::new(VecDeque::new()),
                server: Mutex::new(VecDeque::new()),
            }
        }

        #[inline]
        pub(super) fn enabled(&self) -> bool {
            self.enabled.load(Ordering::Relaxed)
        }

        pub(super) fn set_enabled(&self, on: bool) {
            self.enabled.store(on, Ordering::Relaxed);
        }

        pub(super) fn start_unix_ms(&self) -> u64 {
            self.start_unix_ms
        }

        pub(super) fn now_us(&self) -> u64 {
            self.start.elapsed().as_micros() as u64
        }

        #[inline(never)]
        pub(super) fn record(&self, mut event: Event, at_us: Option<u64>) {
            event.t_us = at_us.unwrap_or_else(|| self.now_us());
            let Ok(mut ring) = self.ring.lock() else {
                return;
            };
            if ring.capacity() == 0 {
                ring.reserve_exact(self.capacity);
            }
            if ring.len() >= self.capacity {
                ring.pop_front();
            }
            event.ev = self.next_ev.fetch_add(1, Ordering::Relaxed);
            ring.push_back(event);
        }

        pub(super) fn pressed(&self, button: Button) {
            if self.enabled() {
                self.pressed[button as usize].store(self.now_us() + 1, Ordering::Relaxed);
            }
        }

        pub(super) fn take_press(&self, button: Button) -> Option<u64> {
            if !self.enabled() {
                return None;
            }
            let at = self.pressed[button as usize]
                .swap(0, Ordering::Relaxed)
                .checked_sub(1)?;
            (self.now_us().saturating_sub(at) <= PRESS_FRESH_US).then_some(at)
        }

        pub(super) fn events(&self) -> Vec<Event> {
            let ring = self.ring.lock();
            ring.map_or_else(|_| Vec::new(), |r| r.iter().copied().collect())
        }

        /// 同号的换成新的；条数上限与事件相同。
        pub(super) fn record_server(&self, records: &[ServerOp]) {
            let Ok(mut held) = self.server.lock() else {
                return;
            };
            for record in records {
                held.retain(|r| r.op != record.op);
                if held.len() >= self.capacity {
                    held.pop_front();
                }
                held.push_back(*record);
            }
        }

        pub(super) fn server_records(&self) -> Vec<ServerOp> {
            let held = self.server.lock();
            held.map_or_else(|_| Vec::new(), |r| r.iter().copied().collect())
        }

        pub(super) fn reserved(&self) -> usize {
            self.ring.lock().map_or(0, |r| r.capacity())
        }
    }
}

/// 一局会话的操作记录。可在线程间共享。
pub struct OpLog {
    #[cfg(feature = "record")]
    inner: imp::Inner,
}

#[cfg_attr(not(feature = "record"), allow(unused_variables))]
impl OpLog {
    /// 最多留 `capacity` 条；缓冲到第一次记录时才分配。
    pub fn new(capacity: usize) -> Self {
        Self {
            #[cfg(feature = "record")]
            inner: imp::Inner::new(capacity),
        }
    }

    /// 此刻是否在记。
    #[inline]
    pub fn enabled(&self) -> bool {
        #[cfg(feature = "record")]
        return self.inner.enabled();
        #[cfg(not(feature = "record"))]
        false
    }

    /// 开或关记录。没编进记录功能时无效。
    pub fn set_enabled(&self, on: bool) {
        #[cfg(feature = "record")]
        self.inner.set_enabled(on);
    }

    /// 记一条，时刻取现在。
    #[inline]
    pub fn record(&self, event: Event) {
        #[cfg(feature = "record")]
        if self.inner.enabled() {
            self.inner.record(event, None);
        }
    }

    /// 记一条发生在 `at_us` 的事件，时刻来自 [`Self::take_press`]。
    #[inline]
    pub fn record_at(&self, event: Event, at_us: u64) {
        #[cfg(feature = "record")]
        if self.inner.enabled() {
            self.inner.record(event, Some(at_us));
        }
    }

    /// 记下某个键刚按下。
    #[inline]
    pub fn pressed(&self, button: Button) {
        #[cfg(feature = "record")]
        self.inner.pressed(button);
    }

    /// 取走这个键的按下时刻；太久以前的不算。
    #[inline]
    pub fn take_press(&self, button: Button) -> Option<u64> {
        #[cfg(feature = "record")]
        return self.inner.take_press(button);
        #[cfg(not(feature = "record"))]
        None
    }

    /// `t_us` 起点的 Unix 毫秒时刻；没编进记录功能时是 0。
    pub fn start_unix_ms(&self) -> u64 {
        #[cfg(feature = "record")]
        return self.inner.start_unix_ms();
        #[cfg(not(feature = "record"))]
        0
    }

    /// 此刻在事件 `t_us` 同一时间轴上的读数；没编进记录功能时是 0。
    pub fn now_us(&self) -> u64 {
        #[cfg(feature = "record")]
        return self.inner.now_us();
        #[cfg(not(feature = "record"))]
        0
    }

    /// 现在留着的事件，按记录顺序。
    pub fn events(&self) -> Vec<Event> {
        #[cfg(feature = "record")]
        return self.inner.events();
        #[cfg(not(feature = "record"))]
        Vec::new()
    }

    /// 收下服务端那一侧的记录。
    pub fn record_server(&self, records: &[ServerOp]) {
        #[cfg(feature = "record")]
        if self.inner.enabled() {
            self.inner.record_server(records);
        }
    }

    /// 现在留着的服务端记录。
    pub fn server_records(&self) -> Vec<ServerOp> {
        #[cfg(feature = "record")]
        return self.inner.server_records();
        #[cfg(not(feature = "record"))]
        Vec::new()
    }

    /// 缓冲已经占下的条数；一次没记过就是 0。
    pub fn reserved(&self) -> usize {
        #[cfg(feature = "record")]
        return self.inner.reserved();
        #[cfg(not(feature = "record"))]
        0
    }
}

impl Default for OpLog {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}
