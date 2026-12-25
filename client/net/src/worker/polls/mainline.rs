//! 底座主线 `MWM2` 只读快照周期轮询与退避状态（不中断会话）。

use super::{Kind, Polled, Polls, Worker};
use mw_network::authority::LiveClient;
use mw_network::Mode;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 正常轮询间隔（250ms）。
const MAINLINE_INTERVAL: Duration = Duration::from_millis(250);
/// 旧服务端或暂未响应时的退避间隔，避免刷包或断连。
const MAINLINE_ERROR_BACKOFF: Duration = Duration::from_secs(3);

/// 底座主线轮询节流状态。
#[derive(Default)]
pub(super) struct MainlineState {
    last_at: Option<Instant>,
    backoff: Duration,
}

impl MainlineState {
    pub(super) fn reset(&mut self) {
        self.last_at = None;
        self.backoff = Duration::ZERO;
    }

    fn due(&self) -> bool {
        self.last_at.is_none_or(|t| t.elapsed() >= self.backoff)
    }

    pub(super) fn note_ok(&mut self) {
        self.backoff = MAINLINE_INTERVAL;
    }

    pub(super) fn note_err(&mut self) {
        self.backoff = MAINLINE_ERROR_BACKOFF;
    }
}

impl Polls {
    pub(in crate::worker) fn trigger_mainline(&mut self) {
        self.mainline.reset();
    }
}

impl Worker {
    pub(super) fn ask_mainline(&mut self, client: &Arc<LiveClient>, mode: Mode) {
        if !self.polls.mainline.due() || !self.polls.idle(Kind::Mainline) {
            return;
        }
        self.polls.mainline.last_at = Some(Instant::now());
        let c = Arc::clone(client);
        self.polls.start(Kind::Mainline, async move {
            Polled::Mainline(
                c.fetch_mainline_view(mode)
                    .await
                    .map(|(_, snap, summary)| (snap, summary)),
            )
        });
    }
}
