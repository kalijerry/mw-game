//! `worker::drops` 单元测试：验证 20 Hz 活跃 / 400 ms 探测窗 / 0 Hz 休眠 / 250 ms 兜底及旧服降级。

use super::drops::{is_unsupported, Pace, BURST, IDLE, NEAR};
use mw_network::RequestError;
use std::time::{Duration, Instant};

#[test]
fn pace_sleeps_when_news_fresh_and_wakes_into_burst() {
    let t0 = Instant::now();
    let mut pace = Pace::new();
    pace.record_fetch(t0);
    // 静止且 News 正常时进入 0 Hz 真正休眠。
    assert_eq!(pace.next_pause(t0, false, true), None);
    // News 不可用时退回 IDLE(250 ms) 兜底。
    assert_eq!(pace.next_pause(t0, false, false), Some(IDLE));
    // 活跃移动期按 NEAR(50 ms / 20 Hz) 轮询。
    assert_eq!(pace.next_pause(t0, true, true), Some(NEAR));

    // 空闲 120 ms 后被唤醒：零额外等待立即探测并进入 BURST(400 ms)。
    let t_wake = t0 + Duration::from_millis(120);
    assert_eq!(pace.on_wake(t_wake), Duration::ZERO);
    assert_eq!(
        pace.next_pause(t_wake + Duration::from_millis(200), false, true),
        Some(NEAR)
    );
    // 探测窗结束后再次进入 0 Hz 休眠。
    assert_eq!(pace.next_pause(t_wake + BURST, false, true), None);

    // 刚拉取 15 ms 后重复唤醒，仍受 NEAR(50 ms) 限流保护。
    let t_recent = t_wake + BURST + Duration::from_millis(50);
    pace.record_fetch(t_recent);
    assert_eq!(
        pace.on_wake(t_recent + Duration::from_millis(15)),
        Duration::from_millis(35)
    );
}

#[test]
fn unsupported_detection_downgrades_old_server_errors() {
    let mut streak = 0;
    assert!(is_unsupported(
        &anyhow::anyhow!("unknown request"),
        &mut streak
    ));
    assert!(is_unsupported(
        &anyhow::Error::new(RequestError::Incompatible),
        &mut streak
    ));
    assert!(is_unsupported(
        &anyhow::Error::new(RequestError::Unknown(99)),
        &mut streak
    ));

    let mut streak = 0;
    assert!(!is_unsupported(
        &anyhow::Error::new(RequestError::Timeout),
        &mut streak
    ));
    assert!(!is_unsupported(
        &anyhow::Error::new(RequestError::Rejected),
        &mut streak
    ));
    assert!(is_unsupported(
        &anyhow::Error::new(RequestError::Rejected),
        &mut streak
    ));
}
