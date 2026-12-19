//! 生物种类名称表与增量位姿的加密传输服务与客户端拉取入口。

use super::actors::{ActorClient, ActorPublication, MAX_BATCHES_PER_REPLY, MAX_REPLY_BYTES};
use super::take;
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::MAX_FRAME;
use std::sync::Mutex;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    time::timeout,
};

pub(crate) const ACTOR_REQUEST: &[u8; 4] = b"MWA1";
const MAX_REPLY_FRAMES: usize = MAX_BATCHES_PER_REPLY + 1;

/// 票据校验函数：返回票据所属的（玩家，会话代次）。只校验票据，不限定区块。
type Authorize = Box<dyn Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync>;

/// 可挂载到 [`crate::Server`] 的只读生物增量同步服务。
///
/// 当前是设计的第 1 步：每个请求都要带有效票据，但**回复仍是全世界的生物数据，
/// 不按玩家视野过滤**。所以它只用于内部测试环境，在分区增量流（第 2 步）完成前
/// 不得用于正式开放的多人世界。构造函数名里的 `world_wide` 就是这个提醒。
pub struct ActorSyncService {
    pub(crate) publication: Mutex<ActorPublication>,
    authorize: Authorize,
}

impl ActorSyncService {
    /// 以初始发布器和票据校验函数创建服务。**回复包含全世界所有生物，不做视野过滤。**
    /// 校验函数每次都须校验完整票据（例如 [`crate::authority::AuthorityGrants::authorize_any`]）。
    pub fn world_wide(
        publication: ActorPublication,
        authorize: impl Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
    ) -> Self {
        Self {
            publication: Mutex::new(publication),
            authorize: Box::new(authorize),
        }
    }

    /// 对发布器执行一次更新（如推进生物并发布增量）。
    pub fn update<R>(&self, f: impl FnOnce(&mut ActorPublication) -> Result<R>) -> Result<R> {
        let mut guard = self
            .publication
            .lock()
            .map_err(|_| anyhow::anyhow!("actor publication unavailable"))?;
        f(&mut guard)
    }

    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        (self.authorize)(&ticket).context("actor access denied")?;
        let have_table = reader.read_u32_le().await?;
        let have_rev = reader.read_u64_le().await?;
        let frames =
            self.update(|pub_| pub_.updates_within(have_table, have_rev, MAX_REPLY_BYTES))?;
        let mut out = (frames.len() as u32).to_le_bytes().to_vec();
        for frame in frames {
            out.extend((frame.len() as u32).to_le_bytes());
            out.extend(frame);
        }
        Ok(out)
    }
}

/// 通过加密连接拉取增量生物名称表和差量的客户端入口。
pub async fn sync_actors(
    addr: std::net::SocketAddr,
    mode: Mode,
    trust: Trust,
    ticket: [u8; 32],
    client: &mut ActorClient,
) -> Result<(Transport, usize)> {
    sync_actors_with(&Session::new(addr, trust), mode, ticket, client).await
}

/// 在调用方持有的会话上拉取，轮询时复用同一条连接。
pub async fn sync_actors_with(
    session: &Session,
    mode: Mode,
    ticket: [u8; 32],
    client: &mut ActorClient,
) -> Result<(Transport, usize)> {
    let mut query = ACTOR_REQUEST.to_vec();
    query.extend(ticket);
    query.extend(client.remote_table_len().to_le_bytes());
    query.extend(client.revision().to_le_bytes());
    let (transport, mut reply) = session.request(mode, &query).await?;
    let raw = timeout(REQUEST_DEADLINE, read_frames(&mut reply))
        .await
        .context("actor sync timed out")??;
    let mut rest = raw.as_slice();
    let count = u32::from_le_bytes(take(&mut rest)?) as usize;
    ensure!(count <= MAX_REPLY_FRAMES, "too many actor frames");
    let mut staged = client.clone();
    for _ in 0..count {
        let len = u32::from_le_bytes(take(&mut rest)?) as usize;
        ensure!(len <= MAX_FRAME, "oversized actor frame");
        let (frame, tail) = rest
            .split_at_checked(len)
            .context("truncated actor frame")?;
        rest = tail;
        staged.apply_frame(frame)?;
    }
    ensure!(rest.is_empty(), "trailing actor sync bytes");
    *client = staged;
    Ok((transport, count))
}

async fn read_frames(reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let count = reader.read_u32_le().await?;
    ensure!(count as usize <= MAX_REPLY_FRAMES, "too many actor frames");
    let mut buf = count.to_le_bytes().to_vec();
    for _ in 0..count {
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_FRAME, "oversized actor frame");
        // 累计大小先检查再分配，不信任对端声明的长度。
        ensure!(
            buf.len() + 4 + len <= MAX_REPLY_BYTES,
            "actor reply exceeds budget"
        );
        buf.extend((len as u32).to_le_bytes());
        let start = buf.len();
        buf.resize(start + len, 0);
        reader.read_exact(&mut buf[start..]).await?;
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(frames: usize, len: usize) -> Vec<u8> {
        let mut out = (frames as u32).to_le_bytes().to_vec();
        for _ in 0..frames {
            out.extend((len as u32).to_le_bytes());
            out.extend(vec![0u8; len]);
        }
        out
    }

    #[tokio::test]
    async fn client_caps_cumulative_reply_size() {
        // 3 帧 × 1 MiB + 前缀 = 3 MiB + 16 字节，在预算内。
        let ok = reply(3, MAX_FRAME);
        assert!(read_frames(&mut ok.as_slice()).await.is_ok());
        // 4 帧 × 1 MiB 加上长度前缀已经超过 4 MiB，必须在读完前拒绝。
        let over = reply(4, MAX_FRAME);
        let error = read_frames(&mut over.as_slice()).await.unwrap_err();
        assert!(error.to_string().contains("budget"), "{error}");
    }
}
