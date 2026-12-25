//! 后台联机工作线程的弱网模拟代理接线。
//!
//! 未开启时零代理开销；一旦控制句柄开启模拟，在本机随机回环端口启动双协议转发代理
//! （UDP/QUIC 与 TCP 共用同一端口），将本会话改道经代理连接真实服务端。
//! 之后修改时延、丢包、限速或关闭模拟，均直接在转发路径上实时生效，无需再次重连。

use super::{Worker, INITIAL_BACKOFF_MS};
use crate::SessionEvent;
use crate::SessionState;
use mw_network::authority::LiveClient;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl Worker {
    /// 会话启动、尚未建连时调用：若弱网模拟已开启，直接从代理启动。
    pub(super) async fn sync_netsim_initial(&mut self) {
        let _ = self.sync_netsim(false).await;
    }

    /// 运行中检查是否需要为当前远端会话接入本机转发代理，并在参数变更时立即触发延迟重测。
    /// 返回 `true` 表示刚刚切换到了新的代理客户端，调用方需一并重启持有旧客户端的后台任务。
    pub(super) async fn sync_netsim(&mut self, reconnect: bool) -> bool {
        if self.client.session().is_local() {
            return false;
        }
        let Some(control) = self.netsim.clone() else {
            return false;
        };
        let cfg = control.get();
        if cfg != self.last_netsim {
            self.last_netsim = cfg;
            if self.connected {
                self.polls.trigger_latency();
            }
        }
        if self.relay.is_some() || !cfg.enabled {
            return false;
        }
        let relay = match mw_network::netsim::Relay::start(self.real_addr, control).await {
            Ok(relay) => relay,
            Err(err) => {
                eprintln!("弱网模拟代理启动失败：{err}");
                return false;
            }
        };
        let proxy_addr = relay.addr();
        self.cfg.addr = proxy_addr;
        self.client = std::sync::Arc::new(LiveClient::new(
            proxy_addr,
            self.cfg.trust.clone(),
            self.cfg.ticket,
        ));
        self.relay = Some(relay);
        self.netsim_routed.store(true, Ordering::Relaxed);
        if let Some(fetcher) = &self.fetcher {
            let _ = fetcher
                .ask
                .send(super::fetcher::Ask::ReplaceClient(self.client.clone()));
        }
        if reconnect {
            if let Some(trail) = self.presence.trail.clone() {
                self.start_mover(trail, None);
            }
            self.reset_scenes();
            self.reset_actors();
            self.connected = false;
            self.outbox.pause();
            self.srv_outbox.pause();
            self.attempt = 0;
            self.backoff_ms = INITIAL_BACKOFF_MS;
            self.next_retry_at = Some(Instant::now());
            self.cooldowns.clear();
            self.polls.trigger_latency();
            self.emit(SessionEvent::StateChanged(SessionState::Connecting));
            return true;
        }
        false
    }
}
