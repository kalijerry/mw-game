//! 远景变化订阅。只下发 256 格分区号，不暴露具体改动坐标。客户端按已有版本续取相交的层。
use super::Key;
use crate::authority::state::{AuthorityState, SimRequest};
use crate::authority::{AuthorityService, LiveClient};
use crate::{dimension::DimScope, limits::REQUEST_DEADLINE, Mode};
use anyhow::{ensure, Context, Result};
use mw_save::{Reader, Writer};
use mw_session::PlayerId;
use mw_world::Coord;
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{oneshot, watch};
use tokio::time::timeout;

pub(crate) const WATCH: &[u8; 4] = b"MWF5";
const MAX: usize = 32;
const LIMIT: usize = 10 + 20 * MAX;
type Signal = (u64, BTreeSet<[Coord; 2]>, watch::Receiver<u64>);
pub(in crate::authority) struct Watch {
    player: PlayerId,
    scope: DimScope,
    from: u64,
    radius: u32,
    reply: oneshot::Sender<Option<Signal>>,
}

impl Watch {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let signal = st
            .in_dim(&self.scope.dim, |st| {
                st.route.dims.admit(self.player, &self.scope).ok()?;
                let [x, _, z] = st.player_feet(self.player)?;
                let (x, z) = (x.floor() as Coord, z.floor() as Coord);
                let mut regions = BTreeSet::new();
                let grants = &st.grants;
                let (next, ready) = st.online.news.far_since(self.from, &self.scope.dim, |pos| {
                    let p = pos.origin();
                    if x.abs_diff(p.x).max(z.abs_diff(p.z)) <= u64::from(self.radius)
                        && grants.far_visible(self.player, &[pos])
                    {
                        if regions.len() == MAX {
                            return false;
                        }
                        regions.insert([p.x.div_euclid(256), p.z.div_euclid(256)]);
                    }
                    true
                });
                Some((next, regions, ready))
            })
            .ok()
            .flatten();
        let _ = self.reply.send(signal);
    }
}

impl AuthorityService {
    pub(crate) async fn respond_far_watch(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let player = self.check_player_access(&ticket)?;
        let scope = DimScope::read(reader).await?;
        let mut from = reader.read_u64_le().await?;
        ensure!(reader.read(&mut [0]).await? == 0, "trailing far watch");
        self.dims
            .admit(player, &scope)
            .map_err(|r| anyhow::Error::from(r.status()))?;
        let permit = match self.far.budget.reserve(player, false) {
            Ok(p) if !self.grants.shares_seed() => p,
            _ => return Ok(Vec::new()),
        };
        for attempt in 0..2 {
            let (reply, rx) = oneshot::channel();
            self.queue.request(SimRequest::FarWatch(Watch {
                player,
                scope: scope.clone(),
                from,
                radius: self.far.budget.limits.radius,
                reply,
            }))?;
            let Some((cursor, keys, mut ready)) = rx.await.context("authority stopped")? else {
                return Ok(Vec::new());
            };
            if attempt == 0
                && from != 0
                && keys.is_empty()
                && timeout(Duration::from_millis(500), ready.changed())
                    .await
                    .is_ok()
            {
                from = cursor;
                continue;
            }
            self.dims
                .admit(player, &scope)
                .map_err(|r| anyhow::Error::from(r.status()))?;
            ensure!(
                self.check_player_access(&ticket)? == player,
                "far ticket changed"
            );
            let mut w = Writer::new();
            w.u64(cursor).u16(keys.len() as u16);
            for [x, z] in keys {
                w.coord(x).coord(z);
            }
            let bytes = w.finish();
            return Ok(if permit.charge(bytes.len()) {
                bytes
            } else {
                Vec::new()
            });
        }
        unreachable!()
    }
}

impl LiveClient {
    /// 等待授权范围里的地形更新。传零建立当前游标，随后返回下一个游标及需要续订的分区。
    pub async fn watch_far(&self, mode: Mode, from: u64) -> Result<(u64, Vec<Key>)> {
        let scope = self.scope();
        let mut ask = WATCH.to_vec();
        ask.extend(self.ticket);
        scope.encode_into(&mut ask);
        ask.extend(from.to_le_bytes());
        let (_, reply) = self.session.request(mode, &ask).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(LIMIT as u64 + 1).read_to_end(&mut bytes),
        )
        .await??;
        ensure!(
            self.scope() == scope && bytes.len() <= LIMIT,
            "invalid far watch"
        );
        parse(&bytes).map_err(anyhow::Error::msg)
    }
}

fn parse(bytes: &[u8]) -> Result<(u64, Vec<Key>), String> {
    let mut r = Reader::new(bytes);
    let cursor = r.u64()?;
    let n = usize::from(r.u16()?);
    if n > MAX || cursor == 0 {
        return Err("invalid far watch count".into());
    }
    let mut keys = Vec::with_capacity(n);
    for _ in 0..n {
        let k = Key {
            at: [r.coord()?, r.coord()?],
            step: 4,
        };
        k.origin().map_err(|e| e.to_string())?;
        keys.push(k);
    }
    if !r.is_empty() {
        return Err("trailing far watch bytes".into());
    }
    Ok((cursor, keys))
}
