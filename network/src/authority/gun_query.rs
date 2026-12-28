//! 舰炮专用快照 MWU2。与载具方块和姿态分开，炮令走带操作号和回执的常规写通道。

pub(super) mod order;
mod wire;

use super::state::{AuthorityState, SimRequest};
use super::{AuthorityService, GunFrame, LiveClient};
use crate::dimension::{DimScope, MAX_SCOPE_BYTES};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{ensure, Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;
use tokio::time::timeout;

pub(crate) const GUN_REQUEST: &[u8; 4] = b"MWU2";

pub(super) struct Query {
    ticket: [u8; 32],
    scope: DimScope,
    reply: oneshot::Sender<Result<GunFrame>>,
}

impl Query {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let _ = self.reply.send(answer(st, &self.ticket, &self.scope));
    }
}

fn answer(st: &mut AuthorityState, ticket: &[u8; 32], scope: &DimScope) -> Result<GunFrame> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("gun access denied")?;
    st.route.dims.admit(player, scope).map_err(|e| e.status())?;
    st.in_dim(&scope.dim, |st| st.gun_frame(player))
}

impl AuthorityService {
    pub(crate) async fn respond_guns(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let player = self.check_player_access(&ticket)?;
        let mut body = Vec::new();
        reader
            .take(MAX_SCOPE_BYTES as u64 + 1)
            .read_to_end(&mut body)
            .await?;
        let scope = DimScope::decode(&body)?;
        self.dims.admit(player, &scope).map_err(|e| e.status())?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::GunQuery(Query {
            ticket,
            scope,
            reply,
        }))?;
        Ok(wire::encode(&rx.await.context("authority stopped")??))
    }
}

impl LiveClient {
    /// 同维度附近舰炮的状态、在飞炮弹和近期落点。可并行查询，按游戏步数丢弃迟到快照。
    pub async fn fetch_guns(&self, mode: Mode) -> Result<(Transport, GunFrame)> {
        let scope = self.scope();
        let mut req = GUN_REQUEST.to_vec();
        req.extend(self.ticket);
        scope.encode_into(&mut req);
        let (transport, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply
                .take(wire::MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes),
        )
        .await
        .context("gun request timed out")??;
        self.ensure_current(&scope)?;
        let frame = wire::decode(&bytes).map_err(anyhow::Error::msg)?;
        ensure!(frame.dim == scope.dim.as_str(), "wrong gun dimension");
        Ok((transport, frame))
    }
}
