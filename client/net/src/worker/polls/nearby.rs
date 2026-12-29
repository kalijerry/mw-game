//! 附近可用箱子合成库存 `MWB2` 周期轮询与退避状态（变化时才上抛事件，不中断会话）。

use super::{Kind, Polled, Worker};
use crate::SessionEvent;
use mw_network::authority::LiveClient;
use mw_network::Mode;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 正常轮询间隔（250ms）。
const NEARBY_INTERVAL: Duration = Duration::from_millis(250);
/// 旧服务端或暂未响应时的退避间隔，避免刷包或断连。
const NEARBY_ERROR_BACKOFF: Duration = Duration::from_secs(3);

/// 附近可用箱子库存轮询节流与去重状态。
#[derive(Default)]
pub(super) struct NearbyState {
    last_at: Option<Instant>,
    backoff: Duration,
    last_items: Option<Vec<(String, u32)>>,
}

impl NearbyState {
    pub(super) fn reset(&mut self) {
        self.last_at = None;
        self.backoff = Duration::ZERO;
        self.last_items = None;
    }

    fn due(&self) -> bool {
        self.last_at.is_none_or(|t| t.elapsed() >= self.backoff)
    }

    fn note_ok(&mut self, items: Vec<(String, u32)>) -> Option<Vec<(String, u32)>> {
        self.backoff = NEARBY_INTERVAL;
        if self.last_items.as_ref() == Some(&items) {
            return None;
        }
        self.last_items = Some(items.clone());
        Some(items)
    }

    fn note_err(&mut self) {
        self.backoff = NEARBY_ERROR_BACKOFF;
    }
}

impl Worker {
    pub(super) fn ask_nearby(&mut self, client: &Arc<LiveClient>, mode: Mode) {
        if !self.polls.nearby.due() || !self.polls.idle(Kind::Nearby) {
            return;
        }
        self.polls.nearby.last_at = Some(Instant::now());
        let c = Arc::clone(client);
        self.polls.start(Kind::Nearby, async move {
            Polled::Nearby(c.fetch_nearby_stock(mode).await.map(|(_, v)| v))
        });
    }

    pub(super) fn apply_nearby(&mut self, result: anyhow::Result<Vec<(String, u32)>>) {
        match result {
            Ok(items) => {
                if let Some(changed) = self.polls.nearby.note_ok(items) {
                    self.emit(SessionEvent::NearbyStock(changed));
                }
            }
            Err(_) => {
                // 旧服务端或暂未就绪时静默退避，不断连、不闪烁。
                self.polls.nearby.note_err();
            }
        }
    }
}
