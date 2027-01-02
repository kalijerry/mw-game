//! 无种子远景的联机入口。只在桌面后台有需求时借用现有加密连接。
use crate::{RemoteChunkSource, RemoteConfig, Trust};
use anyhow::{Context, Result};
pub use mw_network::far_stream::{Key, Reply, Tile, SIDE};
use mw_network::{authority::LiveClient, dimension::DimScope, Mode};
use std::future::Future;
use std::sync::{mpsc, Arc, Weak};
use std::time::Duration;

mod disk;
pub use disk::Disk;

/// 一次进场的远景订阅。重连、换维和销毁游戏局都会使旧句柄失效。
pub struct Link {
    server: String,
    scope: DimScope,
    mode: Mode,
    client: Weak<LiveClient>,
    runtime: tokio::runtime::Handle,
}

impl RemoteChunkSource {
    pub(crate) fn bind_far(&self, client: &Arc<LiveClient>, cfg: &RemoteConfig) {
        if client.session().is_local() || self.land().is_some() {
            return;
        }
        let server = match &cfg.trust {
            Trust::Pinned(pin) => format!("pin:{pin}"),
            Trust::Public(host) => format!("host:{host}:{}", cfg.addr.port()),
            Trust::Inspect => return,
        };
        if let (Ok(mut slot), Ok(runtime)) =
            (self.far.write(), tokio::runtime::Handle::try_current())
        {
            *slot = Some(Arc::new(Link {
                server,
                scope: client.scope(),
                mode: cfg.mode,
                client: Arc::downgrade(client),
                runtime,
            }));
        }
    }

    /// 本次连接可用的远景订阅。已有种子或尚未进场时为空。
    pub fn far_link(&self) -> Option<Arc<Link>> {
        self.far.read().ok()?.clone()
    }
}

impl Link {
    /// 仅包含证书或公服域名身份，不含账号、票据和种子。
    pub fn server(&self) -> &str {
        &self.server
    }
    /// 此次入场的维度键。
    pub fn dimension(&self) -> &str {
        self.scope.dim.as_str()
    }

    /// 从独立取样线程调用。等待期间不会占用联机主循环或渲染线程。
    pub fn fetch(&self, key: Key, previous: Option<Arc<Tile>>) -> Result<Reply> {
        self.request(move |client, mode| async move {
            client.fetch_far(mode, key, previous.as_deref()).await
        })
    }

    /// 从给定游标等待有变化的远景分区，零表示从当前进度开始。
    pub fn watch(&self, from: u64) -> Result<(u64, Vec<Key>)> {
        self.request(move |client, mode| async move { client.watch_far(mode, from).await })
    }

    fn request<T, F>(
        &self,
        ask: impl FnOnce(Arc<LiveClient>, Mode) -> F + Send + 'static,
    ) -> Result<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T>> + Send + 'static,
    {
        let client = self.client.upgrade().context("far session closed")?;
        let (send, recv) = mpsc::sync_channel(1);
        let (mode, scope) = (self.mode, self.scope.clone());
        self.runtime.spawn(async move {
            if client.scope() == scope {
                let reply = ask(client.clone(), mode).await;
                if client.scope() == scope {
                    let _ = send.send(reply);
                }
            }
        });
        recv.recv_timeout(Duration::from_secs(6))
            .context("far request closed")?
    }
}
