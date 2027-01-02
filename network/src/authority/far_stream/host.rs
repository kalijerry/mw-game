//! 远景读取的授权边界。请求中没有玩家坐标，范围只能由服务端已确认的脚点决定。
use super::{cache::Input, overlay, wire, Key, Reply, Tile, MAX_BYTES, REQUEST};
use crate::authority::state::{AuthorityState, SimRequest};
use crate::authority::terrain::TerrainEvent;
use crate::authority::{AuthorityService, LiveClient, TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimScope;
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_world::{Coord, AIR};
use std::collections::BTreeSet;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;
use tokio::time::timeout;

pub(in crate::authority) struct Query {
    player: PlayerId,
    scope: DimScope,
    key: Key,
    since: Option<u64>,
    radius: u32,
    reply: oneshot::Sender<Option<Input>>,
}

impl Query {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let input = st
            .in_dim(&self.scope.dim, |st| self.capture(st))
            .ok()
            .flatten();
        let _ = self.reply.send(input);
    }

    fn capture(&self, st: &AuthorityState) -> Option<Input> {
        st.route.dims.admit(self.player, &self.scope).ok()?;
        let feet = st.player_feet(self.player)?;
        let corner = self.key.origin().ok()?;
        for (lo, p) in corner.into_iter().zip([feet[0], feet[2]]) {
            let center = p.floor() as Coord;
            let hi = lo + self.key.span() - 1;
            if center.abs_diff(lo).max(center.abs_diff(hi)) > u64::from(self.radius) {
                return None;
            }
        }
        let loader = st.far_loader()?;
        let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
        let log = &terrain.log;
        let reset = self.since.is_none_or(|s| s < log.first() || s > log.end());
        let cursor = if reset { log.first() } else { self.since? };
        let mut changes = Vec::new();
        let mut inspect = BTreeSet::new();
        for e in log.since(cursor)? {
            match e {
                TerrainEvent::Edited { at, new, .. } if self.key.slot(at.x, at.z).is_some() => {
                    changes.push((at, new));
                    if !reset && new == AIR && inspect.len() < overlay::WARM {
                        inspect.insert(at.chunk());
                    }
                }
                TerrainEvent::Mounted(pos) if !reset && inspect.len() < overlay::WARM => {
                    let p = pos.origin();
                    if self.key.slot(p.x, p.z).is_some() {
                        inspect.insert(pos);
                    }
                }
                _ => {}
            }
        }
        let (pubs, names) = st.far_sources();
        Some(Input {
            loader,
            end: log.end(),
            reset,
            changes,
            names,
            scenes: overlay::capture(pubs, self.key, reset, inspect),
        })
    }
}

fn wait(ms: u16) -> Vec<u8> {
    let [a, b] = ms.to_le_bytes();
    vec![wire::WAIT, a, b]
}

impl AuthorityService {
    pub(crate) async fn respond_far(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let player = self.check_player_access(&ticket)?;
        let scope = DimScope::read(reader).await?;
        self.dims
            .admit(player, &scope)
            .map_err(|r| anyhow::Error::from(r.status()))?;
        let mut raw = Vec::new();
        reader.take(34).read_to_end(&mut raw).await?;
        let (key, known) = wire::parse(&raw)?;
        if self.grants.shares_seed() {
            return Ok(vec![wire::UNAVAILABLE]);
        }
        let permit = match self.far.budget.enter(player) {
            Ok(p) => p,
            Err(ms) => return Ok(wait(ms)),
        };
        let mut entry = self.far.entry(scope.dim.clone(), key).lock_owned().await;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Far(Query {
            player,
            scope: scope.clone(),
            key,
            since: entry.cursor,
            radius: self.far.budget.limits.radius,
            reply,
        }))?;
        let Some(input) = rx.await.context("authority stopped")? else {
            return Ok(vec![wire::UNAVAILABLE]);
        };
        // 只有别处的地形变过，直接推进游标，不派发压缩任务。
        let (entry, permit) = if !input.reset && input.changes.is_empty() && input.scenes.is_empty()
        {
            entry.cursor = Some(input.end);
            (entry, permit)
        } else {
            tokio::task::spawn_blocking(move || -> Result<_> {
                entry.update(key, input)?;
                Ok((entry, permit))
            })
            .await??
        };
        self.dims
            .admit(player, &scope)
            .map_err(|r| anyhow::Error::from(r.status()))?;
        ensure!(
            player == self.check_player_access(&ticket)?,
            "far ticket changed"
        );
        if !self.grants.far_visible(player, entry.visible()) {
            return Ok(vec![wire::UNAVAILABLE]);
        }
        let data = entry.answer(known);
        Ok(if permit.charge(data.len()) {
            data
        } else {
            wait(1000)
        })
    }
}

impl LiveClient {
    /// 订阅当前维度的远景瓦片，带上上次结果时只传有变化的列与新增外观。
    /// 响应到达时重新核对维度代次；换维前的回复不可覆盖新画面。
    pub async fn fetch_far(&self, mode: Mode, key: Key, previous: Option<&Tile>) -> Result<Reply> {
        key.origin()?;
        ensure!(previous.is_none_or(|t| t.key == key), "wrong far baseline");
        let scope = self.scope();
        let mut ask = REQUEST.to_vec();
        ask.extend(self.ticket);
        scope.encode_into(&mut ask);
        ask.extend(wire::request(
            key,
            previous.map(Tile::index).unwrap_or_default(),
        ));
        let (_, reply) = self.session.request(mode, &ask).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("far tile timed out")??;
        ensure!(self.scope() == scope, "stale far dimension");
        wire::read(key, &bytes, previous)
    }
}
