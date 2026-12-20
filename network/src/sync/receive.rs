//! 在选定的连接上提交一次请求。所有帧都通过校验后才返回新的视图。
use super::{decode::decode, wire, MAX_REPLY, REQUEST};
use crate::{
    limits::REQUEST_DEADLINE, session::Session, snapshot::Transfer, trust::Trust, DimTracker, Mode,
    Transport,
};
use anyhow::{ensure, Context, Result};
use mw_session::OpId;
use mw_wire::{try_seal, Kind, WIRE_VERSION};
use mw_world::{BlockRegistry, ChunkPos};
use std::sync::Arc;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    time::timeout,
};

pub use super::decode::View;

/// 场景读取客户端。票据由宿主提供，不打印或存入磁盘。
pub struct Client {
    session: Arc<Session>,
    ticket: [u8; 32],
    dims: DimTracker,
}

impl Client {
    /// 设置可信服务端及宿主发放的票据。
    pub fn new(addr: std::net::SocketAddr, trust: Trust, ticket: [u8; 32]) -> Self {
        Self::with_session(Arc::new(Session::new(addr, trust)), ticket)
    }

    /// 与其他客户端共用同一条连接会话。
    pub fn with_session(session: Arc<Session>, ticket: [u8; 32]) -> Self {
        Self {
            session,
            ticket,
            dims: DimTracker::default(),
        }
    }

    /// 与同一连接上的其他客户端共用作用域记录。请求带它的当前作用域，低时代的迟到回复被丢弃。
    pub fn with_dims(mut self, dims: DimTracker) -> Self {
        self.dims = dims;
        self
    }

    /// 请求一个场景（仅按方块注册表重映射，掉落物保留远端物品槽位供 `View::drop_item_name` 查询）。
    pub async fn fetch(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
    ) -> Result<(Transport, Transfer, View)> {
        self.fetch_inner(mode, op, pos, base, registry, None).await
    }

    /// 请求一个场景，并按本机物品名称顺序重映射所有掉落物实体载荷；遇未知物品报错拒绝。
    pub async fn fetch_with_items(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
        local_items: &[String],
    ) -> Result<(Transport, Transfer, View)> {
        self.fetch_inner(mode, op, pos, base, registry, Some(local_items))
            .await
    }

    async fn fetch_inner(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
        local_items: Option<&[String]>,
    ) -> Result<(Transport, Transfer, View)> {
        ensure!(
            base.is_none_or(|view| view.scene.pos == pos),
            "cached chunk mismatch"
        );
        ensure!(
            base.is_none_or(|view| view.local_items.as_deref() == local_items),
            "cached item registry mismatch"
        );
        let mut payload = op.0.to_le_bytes().to_vec();
        for n in [pos.x, pos.y, pos.z] {
            payload.extend(n.to_le_bytes());
        }
        payload.extend(base.map_or([0; 32], |v| v.tag));
        let req = wire(try_seal(WIRE_VERSION, Kind::Request, &payload))?;
        let mut query = REQUEST.to_vec();
        query.extend(self.ticket);
        self.dims.current().encode_into(&mut query);
        query.extend((req.len() as u32).to_le_bytes());
        query.extend(req);
        let (transport, mut reply) = self.session.request_in(mode, &query, &self.dims).await?;
        let data = timeout(REQUEST_DEADLINE, read_reply(&mut reply))
            .await
            .context("scene request timed out")??;
        let (how, view) = decode(&data, pos, base, registry, local_items)?;
        Ok((transport, how, view))
    }
}

async fn read_reply(reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let len = reader.read_u32_le().await? as usize;
    ensure!((32..=MAX_REPLY).contains(&len), "bad scene length");
    let mut data = vec![0; len];
    reader.read_exact(&mut data).await?;
    Ok(data)
}
