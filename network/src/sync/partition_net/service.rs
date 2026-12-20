//! 服务端：订阅表、分区历史、快照暂存和当前实体表，按 `MWA2` 请求回复。

use super::codec::encode_chunk;
use super::decode::decode_request_items;
use super::msg::*;
use crate::sync::partition::{
    History, HistoryConfig, Op, SnapshotStore, StoreConfig, Subscriptions, Tracked,
};
use crate::sync::{PartEvent, PartPose};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::{collections::BTreeMap, sync::Mutex, time::Instant};
use tokio::io::{AsyncRead, AsyncReadExt};

/// 区块记录头：区块坐标 12 字节加状态 1 字节，是任何一条回复的最小开销。
pub(super) const RECORD_MIN: usize = 13;

/// 服务配置，均可由服务端设置。
#[derive(Clone, Copy, Debug)]
pub struct PartitionConfig {
    /// 单次请求最多的区块数（不超过协议硬上限）。
    pub max_chunks: usize,
    /// 快照每页最多的实体数。
    pub page_entities: usize,
    /// 增量历史容量。
    pub history: HistoryConfig,
    /// 快照暂存容量。
    pub store: StoreConfig,
}
impl Default for PartitionConfig {
    fn default() -> Self {
        Self {
            max_chunks: 64,
            page_entities: 4096,
            history: HistoryConfig::default(),
            store: StoreConfig::default(),
        }
    }
}

type Authorize = dyn Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync;

pub(super) struct State {
    pub(super) history: History,
    pub(super) subs: Subscriptions,
    pub(super) store: SnapshotStore,
    /// 每个区块当前的实体，由发布的事件维护；快照直接取它，与历史修订号同步。
    pub(super) live: BTreeMap<ChunkPos, BTreeMap<u64, Tracked>>,
}

/// 分区生物同步服务。宿主在世界推进后调用 [`PartitionService::publish`]，在视野变化时调用
/// `grant`/`revoke`，区块卸载时调用 `unload`，玩家离线时调用 `forget_player`。
pub struct PartitionService {
    started: Instant,
    pub(super) cfg: PartitionConfig,
    authorize: Box<Authorize>,
    state: Mutex<State>,
}

impl PartitionService {
    /// 创建服务。校验函数每次都须校验完整票据，只返回票据所属的（玩家，会话代次）。
    pub fn new(
        cfg: PartitionConfig,
        authorize: impl Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
    ) -> Self {
        Self {
            started: Instant::now(),
            cfg,
            authorize: Box::new(authorize),
            state: Mutex::new(State {
                history: History::new(cfg.history),
                subs: Subscriptions::new(),
                store: SnapshotStore::new(cfg.store),
                live: BTreeMap::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 发布一批操作并更新当前实体表。返回发布序号。
    pub fn publish(&self, ops: &[Op]) -> Option<u64> {
        let mut st = self.lock();
        let (seq, events) = st.history.publish_events(ops)?;
        for e in &events {
            apply_live(&mut st.live, e);
        }
        Some(seq)
    }

    /// 授予视野，返回订阅代次。
    pub fn grant(&self, player: PlayerId, chunk: ChunkPos) -> u64 {
        self.lock().subs.grant(player, chunk)
    }

    /// 撤销视野并丢弃该玩家在这个区块的暂存快照。
    pub fn revoke(&self, player: PlayerId, chunk: ChunkPos) -> bool {
        let mut st = self.lock();
        st.store.drop_player_chunk(player, chunk);
        st.subs.revoke(player, chunk)
    }

    /// 撤销玩家的全部视野。
    pub fn revoke_player(&self, player: PlayerId) -> Vec<ChunkPos> {
        let mut st = self.lock();
        st.store.drop_player(player);
        st.subs.revoke_player(player)
    }

    /// 玩家离线：清掉订阅记录与暂存快照。
    pub fn forget_player(&self, player: PlayerId) {
        let mut st = self.lock();
        st.store.drop_player(player);
        st.subs.forget_player(player);
    }

    /// 区块卸载：丢弃历史、当前实体与所有人的暂存快照。再次发布时流代次更新。
    pub fn unload(&self, chunk: ChunkPos) {
        let mut st = self.lock();
        st.history.unload(chunk);
        st.store.drop_chunk(chunk);
        st.live.remove(&chunk);
    }

    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let n = reader.read_u16_le().await? as usize;
        ensure!(
            n <= self.cfg.max_chunks.min(MAX_REQUEST_CHUNKS),
            "too many chunks"
        );
        let mut body = (n as u16).to_le_bytes().to_vec();
        body.resize(2 + n * 48, 0);
        reader.read_exact(&mut body[2..]).await?;
        self.handle(&ticket, &body)
    }

    /// 处理一个请求（票据加请求体，不含 4 字节标记），返回编码后的回复。
    pub fn handle(&self, ticket: &[u8; 32], body: &[u8]) -> Result<Vec<u8>> {
        let (player, _) = (self.authorize)(ticket).context("actor access denied")?;
        let items = decode_request_items(body, self.cfg.max_chunks)?;
        let now = self.started.elapsed().as_millis() as u64;
        let mut st = self.lock();
        let mut out = (items.len() as u16).to_le_bytes().to_vec();
        for (i, item) in items.iter().enumerate() {
            let later = (items.len() - i - 1) * RECORD_MIN;
            let room = MAX_REPLY_BYTES.saturating_sub(out.len() + later);
            let first = i == 0;
            let reply = self.one(&mut st, player, item, room, first, now);
            encode_chunk(&mut out, &reply);
        }
        Ok(out)
    }
}

fn apply_live(live: &mut BTreeMap<ChunkPos, BTreeMap<u64, Tracked>>, e: &PartEvent) {
    match e.delta {
        D::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            let t = Tracked {
                chunk: e.chunk,
                res: e.res,
                seq: e.seq,
                kind_slot,
                pose: PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            };
            live.entry(e.chunk).or_default().insert(id, t);
        }
        D::Moved {
            id,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            if let Some(t) = live
                .get_mut(&e.chunk)
                .and_then(|m| m.get_mut(&id))
                .filter(|t| t.res == e.res)
            {
                t.seq = e.seq;
                t.pose = PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                };
            }
        }
        D::Removed { id } => {
            if let Some(m) = live.get_mut(&e.chunk) {
                if m.get(&id).is_some_and(|t| t.res == e.res) {
                    m.remove(&id);
                }
                if m.is_empty() {
                    live.remove(&e.chunk);
                }
            }
        }
    }
}
