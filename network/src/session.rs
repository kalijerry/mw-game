//! 调用方持有的会话：对面可以是远端服务端，也可以是本进程里的权威服务。
use crate::{
    limits::REQUEST_DEADLINE,
    serve::Handlers,
    traffic::{Counted, Traffic},
    trust::Trust,
    Mode, Transport, REQUEST, RESPONSE,
};
use anyhow::{ensure, Context as _, Result};
use std::{net::SocketAddr, sync::Arc, time::Instant};
use tokio::{io::AsyncReadExt, time::timeout};

mod local;
mod probe;
mod push;
mod reply;
mod wire;
pub use push::PlayerPushStream;
pub(crate) use reply::{Failure, Reply};

/// 一个服务端的会话。由调用方显式持有，没有进程级全局表；丢弃即关闭连接。
///
/// 请求与回复的内容两种对端完全一样，调用方不必区分。
pub struct Session {
    peer: Peer,
    traffic: Arc<Traffic>,
}

enum Peer {
    Wire(Box<wire::Wire>),
    Local(local::Local),
}

impl Session {
    /// 创建尚未连接的会话，首次请求时才建立连接。
    pub fn new(addr: SocketAddr, trust: Trust) -> Self {
        Self::with(Peer::Wire(Box::new(wire::Wire::new(addr, trust))))
    }

    /// 直接问本进程里的权威服务：没有套接字、加密和连接限额，`Mode` 不起作用。
    pub(crate) fn local(handlers: Arc<Handlers>) -> Self {
        Self::with(Peer::Local(local::Local::new(handlers)))
    }

    fn with(peer: Peer) -> Self {
        Self {
            peer,
            traffic: Arc::default(),
        }
    }

    /// 本会话的收发统计。
    pub fn traffic(&self) -> Arc<Traffic> {
        self.traffic.clone()
    }

    /// 探测服务端是否应答，返回实际使用的传输。
    pub async fn probe(&self, mode: Mode) -> Result<Transport> {
        let (transport, mut reply) = self.request(mode, REQUEST).await?;
        timeout(REQUEST_DEADLINE, async {
            let mut buf = [0u8; RESPONSE.len()];
            reply.read_exact(&mut buf).await?;
            ensure!(&buf == RESPONSE, "unexpected probe response");
            Ok(transport)
        })
        .await
        .context("probe timed out")?
    }

    /// 对面是不是本进程里的服务。是的话没有线路可断，也不用重新握手。
    pub fn is_local(&self) -> bool {
        matches!(self.peer, Peer::Local(_))
    }

    /// 发出一个请求并读到状态字节。失败时错误链里带 [`crate::RequestError`]。
    pub(crate) async fn request(
        &self,
        mode: Mode,
        query: &[u8],
    ) -> Result<(Transport, Counted<Reply>)> {
        let since = Instant::now();
        let done = match &self.peer {
            Peer::Wire(wire) => wire.deliver(mode, query).await,
            Peer::Local(local) => local.ask(query).await.map(|r| (Transport::Local, r)),
        };
        self.traffic.asked(query, since, done.is_ok());
        done.map(|(t, reply)| (t, Counted::new(reply, query, self.traffic.clone())))
    }

    /// 进程内会话直接取区块视图，跳过编解码和压缩；远端会话返回 `Ok(None)`。
    pub(crate) async fn fetch_chunks_local(
        &self,
        ticket: [u8; 32],
        scope: &crate::dimension::DimScope,
        wanted: &[(mw_world::ChunkPos, Option<&crate::sync::View>)],
        blocks: &dyn mw_world::BlockRegistry,
        local_tables: &crate::sync::LocalTables,
    ) -> Result<Option<Vec<Result<(crate::snapshot::Transfer, crate::sync::View)>>>> {
        let Peer::Local(local) = &self.peer else {
            return Ok(None);
        };
        let since = Instant::now();
        let done = local
            .fetch_chunks(ticket, scope, wanted, blocks, local_tables)
            .await;
        self.traffic
            .asked(crate::sync::batch::BATCH_REQUEST, since, done.is_ok());
        done.map(Some)
    }

    /// 进程内会话直接取掉落物帧，跳过线格式编解码；远端会话返回 `Ok(None)`。
    pub(crate) async fn fetch_drops_local(
        &self,
        ticket: [u8; 32],
        ask: &crate::authority::DropAsk,
    ) -> Result<Option<crate::authority::DropFrame>> {
        let Peer::Local(local) = &self.peer else {
            return Ok(None);
        };
        let since = Instant::now();
        let done = local.fetch_drops(ticket, ask).await;
        self.traffic
            .asked(crate::authority::DROPS_REQUEST, since, done.is_ok());
        done.map(Some)
    }

    /// 订阅远端玩家位姿主动推送流。
    pub(crate) async fn subscribe_players(
        &self,
        mode: Mode,
        query: &[u8],
    ) -> Result<PlayerPushStream> {
        let since = Instant::now();
        let done = match &self.peer {
            Peer::Wire(wire) => {
                wire.subscribe_players(mode, query, self.traffic.clone())
                    .await
            }
            Peer::Local(local) => local.subscribe_players(query, self.traffic.clone()).await,
        };
        self.traffic.asked(query, since, done.is_ok());
        done
    }
}
