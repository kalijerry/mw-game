//! 轻量掉落物同步查询（`MWD2`）：独立于地形 `Publication` 提供活跃 20 Hz / 休眠 0 Hz 增量流。
//!
//! 远端请求与进程内 `fetch_drops_local` 共用 [`answer`]，保证单人与联机语义一致。

mod publish_diff;
mod tracker;
mod tracker_events;
mod tracker_sync;
mod wire;
mod wire_codec;
mod wire_prims;

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{Context, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(in crate::authority) use publish_diff::{plan_drop_refresh, sync_drop_feed};
pub(in crate::authority) use tracker::DropFeedTracker;
pub(crate) use wire::DROPS_REQUEST;
pub use wire::{
    DropAsk, DropFeedEntry, DropFeedEvent, DropFrame, DropSpaceRef, DROP_ASK_LEN,
    DROP_EVENT_WINDOW_MS, DROP_FLAG_HAS_IMPACT, DROP_FLAG_HAS_SPACE, MAX_DROPS, MAX_DROP_EVENTS,
    MAX_DROP_FRAME, MAX_DROP_REMOVED,
};

/// 模拟线程内鉴权并按当前维度构造观看者的 `DropFrame`。
pub(in crate::authority) fn answer(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    ask: DropAsk,
) -> Result<DropFrame> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("drops sync access denied")?;
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    st.ensure_player(player, ticket, now)?;
    if st.catalog.drops_enabled && !st.drop_feed.is_synced() {
        let now_ms = st.world.now_ms();
        let dim = st.route.cur_dim.as_str().to_owned();
        if let Some((_, snap)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
            let snap = snap.clone();
            st.dim.drop_feed.sync(
                &snap,
                &st.catalog.items,
                st.catalog.explicit_items,
                &dim,
                &st.dim.decks,
                now_ms,
            )?;
        }
    }
    let feet = st.player_feet(player);
    let dim = st.route.cur_dim.as_str();
    Ok(st
        .drop_feed
        .build_frame(player, ticket, feet, &st.grants, dim, ask))
}

impl AuthorityService {
    /// 处理远端 `MWD2` 轻量掉落物同步请求。
    pub(crate) async fn respond_drops(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let ask = DropAsk::read_body(reader).await?;
        self.check_player_access(&ticket)?;
        let frame = self.query_drops(ticket, ask).await?;
        frame.encode()
    }

    /// 进程内零编解码直取 `DropFrame`，与 [`Self::respond_drops`] 共用鉴权与模拟路径。
    pub(crate) async fn fetch_drops_local(
        &self,
        ticket: [u8; 32],
        ask: DropAsk,
    ) -> Result<DropFrame> {
        self.check_player_access(&ticket)?;
        self.query_drops(ticket, ask).await
    }

    async fn query_drops(&self, ticket: [u8; 32], ask: DropAsk) -> Result<DropFrame> {
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::DropsQuery { ticket, ask, reply })?;
        rx.await.context("authority stopped")?
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_tracker;
