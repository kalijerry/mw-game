//! 底座主线只读 HUD 快照查询（`MWM2`）：零改动 `mw-wire`，兼容旧包与纯底座模式。
//!
//! 请求体：`[b"MWM2" (4 字节)][ticket (32 字节)]`。
//! 回复体：`[u32 LE json_len][MainlineHudSnapshot UTF-8 JSON][u8 has_summary][optional summary]`。

use crate::authority::client::LiveClient;
use crate::authority::service::AuthorityService;
use crate::authority::state::SimRequest;
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_mainline::{MainlineHudSnapshot, MainlineVictorySummary};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;
use tokio::time::timeout;

/// 底座主线只读快照查询标记（`MWM2`）。
pub(crate) const MAINLINE_REQUEST: &[u8; 4] = b"MWM2";
/// 主线 HUD JSON 回复字节上限。
pub const MAX_MAINLINE_BYTES: usize = 4096;

/// 编码 `MWM2` 回复帧。
pub(in crate::authority) fn encode_reply(
    snap: &MainlineHudSnapshot,
    summary: Option<MainlineVictorySummary>,
) -> Result<Vec<u8>> {
    let json = serde_json::to_vec(snap).context("encode mainline snapshot")?;
    ensure!(
        json.len() <= MAX_MAINLINE_BYTES,
        "mainline snapshot too large"
    );
    let mut out = Vec::with_capacity(4 + json.len() + 17);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    match summary {
        Some(s) => {
            out.push(1);
            out.extend_from_slice(&s.clear_ms.to_le_bytes());
            out.extend_from_slice(&s.death_count.to_le_bytes());
            out.extend_from_slice(&s.clear_count.to_le_bytes());
        }
        None => out.push(0),
    }
    Ok(out)
}

/// 解码 `MWM2` 回复帧（兼容无尾部摘要的精简帧）。
pub(in crate::authority) fn decode_reply(
    bytes: &[u8],
) -> Result<(MainlineHudSnapshot, Option<MainlineVictorySummary>)> {
    ensure!(bytes.len() >= 4, "truncated mainline reply");
    let len = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    ensure!(len <= MAX_MAINLINE_BYTES, "mainline reply exceeds limit");
    ensure!(bytes.len() >= 4 + len, "truncated mainline json");
    let snap: MainlineHudSnapshot =
        serde_json::from_slice(&bytes[4..4 + len]).context("decode mainline snapshot")?;
    let tail = &bytes[4 + len..];
    let summary = match tail.first().copied() {
        None | Some(0) => None,
        Some(1) => {
            ensure!(tail.len() == 17, "truncated mainline summary");
            Some(MainlineVictorySummary {
                clear_ms: u64::from_le_bytes(tail[1..9].try_into()?),
                death_count: u32::from_le_bytes(tail[9..13].try_into()?),
                clear_count: u32::from_le_bytes(tail[13..17].try_into()?),
            })
        }
        Some(flag) => anyhow::bail!("invalid mainline summary flag {flag}"),
    };
    Ok((snap, summary))
}

impl AuthorityService {
    /// 处理 `MWM2` 主线只读 HUD 快照查询请求。
    pub(crate) async fn respond_mainline(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::MainlineQuery { ticket, reply })?;
        let (snap, summary) = rx.await.context("authority stopped")??;
        encode_reply(&snap, summary)
    }
}

/// 在模拟线程上鉴权并构建当前玩家的只读主线 HUD 快照与通关汇总。
pub(in crate::authority) fn answer(
    st: &mut crate::authority::state::AuthorityState,
    ticket: &[u8; 32],
) -> Result<(MainlineHudSnapshot, Option<MainlineVictorySummary>)> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("mainline access denied")?;
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    let pos = st.player_feet(player).map(|f| {
        [
            f[0].floor() as Coord,
            f[1].floor() as Coord,
            f[2].floor() as Coord,
        ]
    });
    let (mut snap, summary) = st.story.mainline.view(pos);
    // 首领血条只给在圣所里的人看，回了主世界就收起来。
    snap.boss_active &= st.route.dims.current(player).dim.as_str() == mw_mainline::VOID_SANCTUM_DIM;
    Ok((snap, summary))
}

impl LiveClient {
    /// 拉取服务端只读的 [`MainlineHudSnapshot`]。
    pub async fn fetch_mainline(&self, mode: Mode) -> Result<(Transport, MainlineHudSnapshot)> {
        let (transport, snap, _) = self.fetch_mainline_view(mode).await?;
        Ok((transport, snap))
    }

    /// 拉取服务端只读的 [`MainlineHudSnapshot`] 及已通关时的 [`MainlineVictorySummary`]。
    pub async fn fetch_mainline_view(
        &self,
        mode: Mode,
    ) -> Result<(
        Transport,
        MainlineHudSnapshot,
        Option<MainlineVictorySummary>,
    )> {
        let mut req = Vec::with_capacity(MAINLINE_REQUEST.len() + 32);
        req.extend_from_slice(MAINLINE_REQUEST);
        req.extend_from_slice(&self.ticket);
        let (transport, reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, async {
            let mut buf = Vec::new();
            reply
                .take((MAX_MAINLINE_BYTES + 64) as u64)
                .read_to_end(&mut buf)
                .await?;
            Ok::<_, anyhow::Error>(buf)
        })
        .await
        .context("mainline request timed out")??;
        let (snap, summary) = decode_reply(&data)?;
        Ok((transport, snap, summary))
    }
}
