//! 造型分享请求（`MWV3` 设定 / `MWV4` 快照）的传输收发与模拟线程封装。
use super::{wardrobe::WardrobeReply, AuthorityState};
use crate::{
    authority::{dispatch::SimRequest, AuthorityService, LiveClient},
    dimension::DimScope,
    limits::REQUEST_DEADLINE,
    Mode, RequestError, Transport,
};
use anyhow::{ensure, Context, Result};
use mw_session::RateKind;
use mw_wire::{WardrobeChoice, WardrobeSnapshot, MAX_WARDROBE_REQ_BYTES, WARDROBE_VERSION};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::oneshot,
    time::timeout,
};

/// 设置本人造型分享选择的请求标签。
pub(crate) const WARDROBE_SET_REQUEST: &[u8; 4] = b"MWV3";
/// 拉取当前可见玩家完整造型快照的请求标签。
pub(crate) const WARDROBE_SNAP_REQUEST: &[u8; 4] = b"MWV4";

/// 模拟线程处理的造型设定请求。
pub(crate) struct SetWardrobe {
    ticket: [u8; 32],
    raw: Vec<u8>,
    reply: oneshot::Sender<WardrobeReply>,
}

impl SetWardrobe {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let _ = self
            .reply
            .send(st.set_wardrobe_raw(&self.ticket, &self.raw));
    }
}

/// 模拟线程处理的造型快照查询。
pub(crate) struct SnapWardrobe {
    ticket: [u8; 32],
    scope: DimScope,
    reply: oneshot::Sender<Result<Option<WardrobeSnapshot>>>,
}

impl SnapWardrobe {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let res = st.in_dim(&self.scope.dim.clone(), |st| {
            st.wardrobe_snapshot_for(&self.ticket, &self.scope)
        });
        let _ = self.reply.send(res.and_then(|r| r));
    }
}

impl AuthorityService {
    /// 先校验声明长度再分配缓冲，撤销选择（`[1, 0]`）优先通过限流。
    pub(crate) async fn respond_wardrobe_set(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let Some((player, _)) = self.grants.authorize_any(&ticket) else {
            return Ok(WardrobeReply::Rejected.encode());
        };
        let len = reader.read_u16_le().await? as usize;
        if len == 0 || len > MAX_WARDROBE_REQ_BYTES {
            return Ok(WardrobeReply::Rejected.encode());
        }
        let mut raw = vec![0u8; len];
        reader.read_exact(&mut raw).await?;
        let is_revoke = raw == [WARDROBE_VERSION, 0];
        if !is_revoke && !self.grants.is_host(player) {
            let now_ms = self.started.elapsed().as_millis() as u64;
            let mut rl = self.rate_limiter.lock().unwrap_or_else(|e| e.into_inner());
            if rl.check(player, RateKind::Command, now_ms).is_err() {
                return Err(RequestError::Busy.into());
            }
        }
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::SetWardrobe(SetWardrobe { ticket, raw, reply }))?;
        Ok(rx.await.context("authority stopped")?.encode())
    }

    /// 返回当前可见玩家完整造型快照；功能关闭时仅返回 `[0u8]`。
    pub(crate) async fn respond_wardrobe_snap(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("wardrobe access denied")?;
        let scope = DimScope::read(reader).await?;
        self.dims
            .admit(player, &scope)
            .map_err(|r| anyhow::Error::from(r.status()))?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::WardrobeSnapshot(SnapWardrobe {
                ticket,
                scope,
                reply,
            }))?;
        match rx.await.context("authority stopped")?? {
            None => Ok(vec![0]),
            Some(snap) => {
                let body = snap
                    .encode_snapshot()
                    .map_err(|e| anyhow::anyhow!("invalid wardrobe snapshot: {e:?}"))?;
                let mut out = Vec::with_capacity(1 + body.len());
                out.push(1);
                out.extend_from_slice(&body);
                Ok(out)
            }
        }
    }
}

impl LiveClient {
    /// 上报本人当前分享的造型（`None` 表示撤销）。
    pub async fn set_wardrobe(
        &self,
        mode: Mode,
        look: Option<mw_wire::OutfitRef>,
    ) -> Result<(Transport, WardrobeReply)> {
        let raw = WardrobeChoice::new(look)
            .encode()
            .map_err(|e| anyhow::anyhow!("invalid wardrobe choice: {e:?}"))?;
        self.set_wardrobe_raw(mode, &raw).await
    }

    /// 发送原始造型负载（供协议边界与拒收测试使用）。
    pub async fn set_wardrobe_raw(
        &self,
        mode: Mode,
        raw: &[u8],
    ) -> Result<(Transport, WardrobeReply)> {
        let len = u16::try_from(raw.len()).unwrap_or(u16::MAX);
        let mut req = Vec::with_capacity(4 + 32 + 2 + raw.len());
        req.extend_from_slice(WARDROBE_SET_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&len.to_le_bytes());
        req.extend_from_slice(raw);
        let (transport, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(32).read_to_end(&mut bytes))
            .await
            .context("wardrobe request timed out")??;
        Ok((transport, WardrobeReply::decode(&bytes)?))
    }

    /// 拉取当前可见玩家完整造型快照（用于解除屏蔽或重新开放接收）。
    pub async fn fetch_wardrobe_snapshot(
        &self,
        mode: Mode,
    ) -> Result<(Transport, Option<WardrobeSnapshot>)> {
        let scope = self.scope();
        let mut req = Vec::with_capacity(4 + 32 + 16);
        req.extend_from_slice(WARDROBE_SNAP_REQUEST);
        req.extend_from_slice(&self.ticket);
        scope.encode_into(&mut req);
        let (transport, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(128 * 1024 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("wardrobe snapshot timed out")??;
        ensure!(bytes.len() <= 128 * 1024, "wardrobe snapshot too large");
        self.ensure_current(&scope)?;
        match bytes.first().copied() {
            Some(0) if bytes.len() == 1 => Ok((transport, None)),
            Some(1) => {
                let snap = WardrobeSnapshot::decode_snapshot(&bytes[1..])
                    .map_err(|e| anyhow::anyhow!("invalid wardrobe snapshot: {e:?}"))?;
                Ok((transport, Some(snap)))
            }
            _ => anyhow::bail!("invalid wardrobe snapshot reply"),
        }
    }
}
