//! `MWD2` 轻量掉落物轮询的节拍器、游标状态与旧服降级判定。

use super::{Duration, Instant};
use mw_network::RequestError;
use mw_world::ChunkPos;

/// 存在未休眠掉落物或处于探测窗内时的拉取周期（20 Hz）。
pub(in crate::worker) const NEAR: Duration = Duration::from_millis(50);
/// 唤醒后的短时高频探测窗口。
pub(in crate::worker) const BURST: Duration = Duration::from_millis(400);
/// 静止且 `MWW1` `News` 不可用时的兜底轮询间隔。
pub(in crate::worker) const IDLE: Duration = Duration::from_millis(250);
/// 瞬态出错后首次重试间隔，指数退避至 `FAILED`。
pub(super) const RETRY: Duration = Duration::from_millis(100);
/// 连续瞬态出错的最大退避间隔。
pub(super) const FAILED: Duration = Duration::from_secs(1);
/// 连续收到 `RequestError::Rejected` 达到该次数即认定旧服不支持 `MWD2` 并静默降级。
const REJECT_LIMIT: u8 = 2;

/// 掉落物轮询节拍器：活跃或探测窗内 `NEAR`，静止且 `News` 健康时 `None`（0 Hz 休眠）。
pub(in crate::worker) struct Pace {
    burst_until: Option<Instant>,
    last_fetch: Option<Instant>,
}

impl Pace {
    pub(in crate::worker) fn new() -> Self {
        Self {
            burst_until: None,
            last_fetch: None,
        }
    }

    pub(in crate::worker) fn record_fetch(&mut self, now: Instant) {
        self.last_fetch = Some(now);
    }

    pub(in crate::worker) fn on_wake(&mut self, now: Instant) -> Duration {
        self.burst_until = Some(now + BURST);
        match self.last_fetch {
            Some(last) => NEAR.saturating_sub(now.saturating_duration_since(last)),
            None => Duration::ZERO,
        }
    }

    pub(in crate::worker) fn next_pause(
        &mut self,
        now: Instant,
        active_moving: bool,
        news_fresh: bool,
    ) -> Option<Duration> {
        if active_moving || self.burst_until.is_some_and(|until| now < until) {
            return Some(NEAR);
        }
        self.burst_until = None;
        if news_fresh {
            None
        } else {
            Some(IDLE)
        }
    }
}

/// 判断服务端是否不支持 `MWD2`，需要静默退回既有区块同步。
pub(in crate::worker) fn is_unsupported(err: &anyhow::Error, rejected_streak: &mut u8) -> bool {
    let code = RequestError::of(err);
    if matches!(
        code,
        Some(RequestError::Incompatible | RequestError::Unknown(_))
    ) || err.to_string().contains("unknown request")
    {
        return true;
    }
    if code == Some(RequestError::Rejected) {
        *rejected_streak = rejected_streak.saturating_add(1);
        return *rejected_streak >= REJECT_LIMIT;
    }
    *rejected_streak = 0;
    false
}

/// 后台任务运行游标，随 `epoch` 变化整体重置。
pub(super) struct Cursor {
    pub(super) epoch: u64,
    pub(super) chunk: Option<ChunkPos>,
    pub(super) last_rev: u64,
    pub(super) last_event_seq: u64,
    pub(super) want_full: bool,
    pub(super) active_moving: bool,
    pub(super) emitted_once: bool,
    pub(super) unsupported: bool,
    pub(super) rejected_streak: u8,
    pub(super) retry: Duration,
    pub(super) pace: Pace,
    pub(super) need_fetch: bool,
}

impl Cursor {
    pub(super) fn new(epoch: u64, chunk: Option<ChunkPos>) -> Self {
        Self {
            epoch,
            chunk,
            last_rev: 0,
            last_event_seq: 0,
            want_full: true,
            active_moving: false,
            emitted_once: false,
            unsupported: false,
            rejected_streak: 0,
            retry: RETRY,
            pace: Pace::new(),
            need_fetch: true,
        }
    }
}
