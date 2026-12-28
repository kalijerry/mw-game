//! 载具的位置查询（`MWU1`）：客户端每秒约二十次取回周围载具此刻的姿态。驾驶按键另走 [`helm`]。
//!
//! 方块只在客户端手里的那份过时时才带上，平时一辆不到一百字节。编解码在 [`wire`]。

mod armor;
mod forms;
pub(super) mod helm;
mod telemetry;
mod wire;

use mw_coord::Coord;
pub use wire::VEHICLE_RANGE;
pub(crate) use wire::{decode_frame, encode_ask, MAX_ASK, MAX_FRAME};

use super::command::chunk_of_block;
use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_fleet::{SpaceFallView, VehicleAsk, VehicleFrame, VehicleView};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const VEHICLE_REQUEST: &[u8; 4] = b"MWU1";

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    ask: VehicleAsk,
    reply: oneshot::Sender<Result<VehicleFrame>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, &self.ask))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

fn answer(st: &mut AuthorityState, ticket: &[u8; 32], ask: &VehicleAsk) -> Result<VehicleFrame> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("vehicle access denied")?;
    let feet = st.player_feet(player).context("not placed yet")?;
    let now_ms = st.world.now_ms();
    let told = st.decks.untold(player);
    let mut frame = VehicleFrame {
        now_ms,
        dim: st.route.cur_dim.as_str().to_owned(),
        told,
        riders: st.wildlife.riders_near(|at| {
            let far = |i: usize| (at[i] - feet[i]).powi(2);
            (0..3).map(far).sum::<f64>().sqrt() <= VEHICLE_RANGE
        }),
        ..VehicleFrame::default()
    };
    let mut visible_hosts = visible_ring_hosts(st, ticket, feet);
    let Some(yard) = st.dim.decks.yard.as_mut() else {
        frame.space_falls = collect_space_falls(st, &visible_hosts);
        return Ok(frame);
    };
    let driving = yard.driven_by(player);
    frame.driving = driving.map(|k| k.0);
    frame.gauge = driving.map_or_else(Default::default, |k| yard.fleet.gauge(k, &yard.docked));
    let known: BTreeMap<u32, u64> = ask.known.iter().copied().collect();
    let mut near: Vec<_> = yard
        .fleet
        .keys()
        .filter_map(|key| {
            let pose = yard.fleet.pose(key)?;
            let away = (0..3)
                .map(|i| (pose.at[i] - feet[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            let at = pose.at.map(|v| v.floor() as Coord);
            let seen = st
                .grants
                .authorize(ticket, BlockPos::new(at[0], at[1], at[2]).chunk());
            (away <= VEHICLE_RANGE && seen.is_some()).then_some((away, key, pose))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(wire::MAX_VEHICLES);
    let mut room = wire::MAX_CELLS;
    let mut visible_keys = Vec::with_capacity(near.len());
    let mut newcomers = BTreeSet::new();
    for (_, key, pose) in near {
        visible_hosts.insert(key.0);
        let Some((revision, space)) = st.decks.craft(key) else {
            continue;
        };
        let stale = known.get(&key.0) != Some(&revision);
        if !known.contains_key(&key.0) {
            newcomers.insert(key);
        }
        visible_keys.push(key);
        let blocks = stale
            .then(|| wire::blocks_of(space, &st.catalog.block_names))
            // 近的先发，装不下的留到下一次。
            .filter(|b| b.cells.len() <= room);
        room -= blocks.as_ref().map_or(0, |b| b.cells.len());
        let Some(yard) = st.decks.yard.as_ref() else {
            break;
        };
        frame.vehicles.push(VehicleView {
            key: key.0,
            revision,
            core: yard.fleet.core(key).map(|p| [p.x, p.y, p.z]),
            heading: yard.fleet.heading(key).unwrap_or_default(),
            driver: yard.drivers.get(&key).map(|d| d.player.0),
            levers: yard
                .fleet
                .controls(key)
                .map_or([0.0; 3], |c| [c.throttle, c.steer, c.lift]),
            pose,
            blocks,
            telemetry: yard.fleet.telemetry_view(key),
        });
    }
    if let Some(yard) = st.decks.yard.as_mut() {
        frame.armor_deltas =
            yard.fleet
                .collect_armor_deltas_for_client(player.0, &visible_keys, &newcomers);
    }
    frame.space_falls = collect_space_falls(st, &visible_hosts);
    Ok(frame)
}

fn visible_ring_hosts(st: &AuthorityState, ticket: &[u8; 32], feet: [f64; 3]) -> BTreeSet<u32> {
    let allowed = |at: [Coord; 3]| st.grants.authorize(ticket, chunk_of_block(&at)).is_some();
    let block = |at: [f64; 3]| at.map(|v| v.floor() as Coord);
    st.decks
        .rings()
        .filter(|(key, at, ..)| {
            let near = st.decks.near_rim(*key, feet);
            allowed(block(*at)) || near.is_some_and(|p| allowed(block(p)))
        })
        .map(|(key, ..)| key)
        .collect()
}

fn collect_space_falls(st: &AuthorityState, visible_hosts: &BTreeSet<u32>) -> Vec<SpaceFallView> {
    if visible_hosts.is_empty() {
        return Vec::new();
    }
    st.decks
        .fall
        .bodies()
        .filter(|b| visible_hosts.contains(&b.host.0))
        .take(wire::MAX_SPACE_FALLS)
        .map(|b| SpaceFallView {
            id: b.id,
            host: b.host.0,
            pos: b.pos,
            vel: b.vel,
            cells: b
                .cells
                .iter()
                .map(|c| {
                    let name = st
                        .catalog
                        .block_names
                        .get(c.block.0 as usize)
                        .cloned()
                        .unwrap_or_default();
                    (c.offset, name)
                })
                .collect(),
        })
        .collect()
}

impl AuthorityService {
    pub(crate) async fn respond_vehicles(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = Vec::new();
        reader
            .take(MAX_ASK as u64 + 1)
            .read_to_end(&mut raw)
            .await?;
        ensure!(raw.len() <= MAX_ASK, "vehicle request too large");
        self.check_player_access(&ticket)?;
        let ask = wire::decode_ask(&raw)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::VehicleQuery(Query { ticket, ask, reply }))?;
        let frame = rx.await.context("authority stopped")??;
        Ok(wire::encode_frame(&frame))
    }
}
