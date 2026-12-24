//! 服务端：订阅表、分区历史、快照暂存和当前实体表，按 `MWA3` 请求回复。

use super::codec::{encode_chunk, encode_head, table_bytes};
use super::decode::decode_request;
use super::live::apply_live;
use super::msg::*;
use crate::sync::partition::{
    Access, History, HistoryConfig, Op, SnapshotStore, StoreConfig, Subscriptions, Tracked,
};
use crate::RequestError;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::{collections::BTreeMap, sync::Mutex, time::Instant};
mod handle_at;

/// 过期清理最多每隔这么久做一次（毫秒），请求路径上不会每次都扫描。
const SWEEP_EVERY_MS: u64 = 250;

/// 服务配置，均可由服务端设置。
#[derive(Clone, Copy, Debug)]
pub struct PartitionConfig {
    /// 单次请求最多的区块数（不超过协议硬上限 [`MAX_REQUEST_CHUNKS`]）。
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
    /// 本次可见期内首次读取的（订阅代次、流代次、修订号），客户端不得自行降低基线。
    pub(super) floors: BTreeMap<(PlayerId, ChunkPos), (u64, u64, u64)>,
    swept_at: u64,
    server_seq: u64,
    pub(super) stats: super::PartitionStats,
}

/// 分区生物同步服务。宿主在世界推进后调用 [`PartitionService::publish`]，在视野变化时调用
/// `grant`/`revoke`，区块卸载时调用 `unload`，玩家离线时调用 `forget_player`，并定期调用
/// `maintain` 清理无人续传的过期快照（请求路径上也会顺带清理）。
pub struct PartitionService {
    started: Instant,
    pub(super) cfg: PartitionConfig,
    names: Vec<String>,
    authorize: Box<Authorize>,
    pub(super) state: Mutex<State>,
}

impl PartitionService {
    /// 创建服务。`names` 是权威的生物种类名称表（槽号即下标），随回复下发给已鉴权的客户端。
    /// 校验函数每次都须校验完整票据，只返回票据所属的（玩家，会话代次）。
    pub fn new(
        cfg: PartitionConfig,
        names: Vec<String>,
        authorize: impl Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
    ) -> Result<Self> {
        ensure!(
            cfg.page_entities > 0,
            "actor page must hold at least one entity"
        );
        ensure!(
            (1..=MAX_REQUEST_CHUNKS).contains(&cfg.max_chunks),
            "max_chunks must be within 1..={MAX_REQUEST_CHUNKS}"
        );
        ensure!(
            names
                .iter()
                .all(|n| (1..=MAX_NAME_BYTES).contains(&n.len())),
            "actor kind names must be 1..={MAX_NAME_BYTES} bytes"
        );
        ensure!(cfg.page_entities > 0, "empty snapshot page");
        ensure!(u32::try_from(names.len()).is_ok(), "actor table too large");
        ensure!(
            names
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == names.len(),
            "duplicate actor kind"
        );
        Ok(Self {
            started: Instant::now(),
            cfg,
            names,
            authorize: Box::new(authorize),
            state: Mutex::new(State {
                history: History::new(cfg.history),
                subs: Subscriptions::new(),
                store: SnapshotStore::new(cfg.store),
                live: BTreeMap::new(),
                floors: BTreeMap::new(),
                swept_at: 0,
                server_seq: 0,
                stats: Default::default(),
            }),
        })
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 发布一批操作并更新当前实体表。返回发布序号，空批或未知种类槽整批不发布，返回 None。
    pub fn publish(&self, ops: &[Op]) -> Option<u64> {
        if ops.iter().any(|op| match op {
            Op::Spawn {
                delta: D::Spawned { kind_slot, .. },
                ..
            } => *kind_slot as usize >= self.names.len(),
            _ => false,
        }) {
            return None;
        }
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
        st.floors.remove(&(player, chunk));
        st.store.drop_player_chunk(player, chunk);
        st.subs.revoke(player, chunk)
    }

    /// 撤销玩家的全部视野。
    pub fn revoke_player(&self, player: PlayerId) -> Vec<ChunkPos> {
        let mut st = self.lock();
        st.floors.retain(|(p, _), _| *p != player);
        st.store.drop_player(player);
        st.subs.revoke_player(player)
    }

    /// 玩家离线：清掉订阅记录与暂存快照。
    pub fn forget_player(&self, player: PlayerId) {
        let mut st = self.lock();
        st.floors.retain(|(p, _), _| *p != player);
        st.store.drop_player(player);
        st.subs.forget_player(player);
    }

    /// 区块卸载：丢弃历史、当前实体与所有人的暂存快照。再次发布时流代次更新。
    pub fn unload(&self, chunk: ChunkPos) {
        let mut st = self.lock();
        st.floors.retain(|(_, c), _| *c != chunk);
        st.history.unload(chunk);
        st.store.drop_chunk(chunk);
        st.live.remove(&chunk);
    }

    /// 清理过期的暂存快照，返回清理数。宿主可以定期调用；请求路径上也会顺带清理。
    pub fn maintain(&self) -> usize {
        let now = self.now_ms();
        self.lock().store.expire(now)
    }

    #[cfg(test)]
    pub(super) fn maintain_at(&self, now: u64) -> usize {
        self.lock().store.expire(now)
    }

    /// 当前暂存字节与快照数，用于校准预算。
    pub fn staged(&self) -> (usize, usize) {
        let s = self.lock().store.stats();
        (s.bytes, s.staged)
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// 处理一个请求（票据之后的请求体，不含 4 字节标记），返回编码后的回复。
    pub fn handle(&self, ticket: &[u8; 32], body: &[u8]) -> Result<Vec<u8>> {
        self.handle_at(ticket, body, self.now_ms())
    }
}
