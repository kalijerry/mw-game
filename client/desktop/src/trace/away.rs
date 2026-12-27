//! 哪些时间是主动等的：限帧、窗口失焦、看不见。这些不算慢帧，也不触发自动留存。

use mw_telemetry::trace;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 从上一帧到现在主动等待的纳秒数。
static IDLE: AtomicU64 = AtomicU64::new(0);

/// 上一帧开始的时刻，和从那时起窗口有没有看不见过。
struct Last {
    at: Instant,
    away: bool,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// 主动等过这么久，不算进这一帧的快慢。
pub fn waited(time: Duration) {
    IDLE.fetch_add(time.as_nanos() as u64, Relaxed);
}

/// 每帧开始时调用一次。看不见过就把上一帧到现在整段记成等待。
/// 只是失焦时照常出帧，限到每秒 30 帧的那段由 [`waited`] 记，这里再记就算了两遍，会盖住真的慢帧。
pub fn begin(now: Instant) {
    let Ok(mut last) = LAST.lock() else { return };
    let before = last.replace(Last {
        at: now,
        away: false,
    });
    if let Some(from) = before.filter(|l| l.away).map(|l| l.at) {
        trace::past("away", from, now);
        waited(now.saturating_duration_since(from));
    }
}

/// 进世界时调用：之前停在菜单和加载页的时间不算进第一帧，第一帧自己的停顿照常算。
pub fn entered() {
    if let Ok(mut last) = LAST.lock() {
        // 留一个起点：进世界时窗口正最小化，恢复前的时间才扣得掉。
        *last = Some(Last {
            at: Instant::now(),
            away: false,
        });
    }
    take();
    trace::restart_frame();
    if let Some(hub) = crate::probe::telemetry_hub() {
        hub.restart_frame();
    }
}

/// 窗口看不见、没有画的时候调用。
pub fn hidden() {
    if let Some(last) = LAST.lock().ok().as_mut().and_then(|l| l.as_mut()) {
        last.away = true;
    }
}

/// 取走攒下的等待时间。
pub(super) fn take() -> u64 {
    IDLE.swap(0, Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_away_counts_until_the_first_frame_back() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        begin(at(0));
        begin(at(10));
        assert_eq!(take(), 0);
        // 失焦时干了 60 毫秒、限帧等了 26 毫秒：只有等的那段算。
        waited(Duration::from_millis(26));
        begin(at(96));
        assert_eq!(take(), 26_000_000, "失焦时真的慢要看得见");
        hidden();
        begin(at(5096));
        assert_eq!(take(), 5_000_000_000, "最小化期间没有帧");
        begin(at(5106));
        waited(Duration::from_millis(3));
        assert_eq!(take(), 3_000_000);
        waited(Duration::from_millis(9));
        entered();
        begin(at(90_000));
        assert_eq!(take(), 0, "进世界前的等待清掉，第一帧从头计");
        entered();
        hidden();
        begin(Instant::now() + Duration::from_secs(5));
        assert!(take() >= 5_000_000_000, "最小化着进世界，恢复前不算");
    }
}
