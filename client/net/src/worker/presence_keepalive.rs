//! 在场续约与重新入场。
//!
//! 传送到远处或走进没载入的地形时，本机在区块到齐前没有位置可报。服务端的在场租约只有几秒，
//! 过期就收回视距，区块随之要不到，两边互相等。所以续约单独按时发，不看有没有位置。
use super::presence::{Lease, Outcome};
use super::presence_meta::{send_point, StampTracker};
use super::{Duration, Worker};
use mw_network::authority::{LiveClient, PlayerMove};
use mw_network::{Mode, RequestError};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

/// 多久续一次，要比服务端的租约短得多。
const EVERY: Duration = Duration::from_secs(1);

pub(super) async fn run(
    client: Arc<LiveClient>,
    mode: Mode,
    lease: watch::Receiver<Lease>,
    stamps: StampTracker,
    done: mpsc::UnboundedSender<Outcome>,
) {
    let mut ticker = tokio::time::interval(EVERY);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        let lease = *lease.borrow();
        if lease.id == 0 {
            continue;
        }
        let sent = send_point(&client, mode, PlayerMove::keepalive(lease.id), &stamps).await;
        // 只报租约没了；忙和超时下一秒再发，连接问题由别处的请求发现。
        match sent {
            Err(e) if RequestError::of(&e) == Some(RequestError::Rejected) => {
                let result = Err(e);
                if done.send(Outcome { lease, result }).is_err() {
                    return;
                }
            }
            _ => {}
        }
    }
}

impl Worker {
    /// 向服务端领在场租约；失败就进重连，返回 `false`。
    pub(super) async fn join_presence(&mut self) -> bool {
        let join = PlayerMove::default();
        match send_point(&self.client, self.cfg.mode, join, &self.presence.stamps).await {
            Ok((_, reply)) => {
                self.presence.lease = reply.lease;
                self.presence.rejoin = false;
                true
            }
            Err(e) => {
                self.enter_reconnect(e.to_string());
                false
            }
        }
    }
}
