//! 工作线程构造：从 `worker.rs` 拆出 `Worker::over`（及测试用的 `Worker::new`），保持主模块精简。

use super::{
    attacks, death, decks, presence, quest, vehicles, wild_rota, Worker, INITIAL_BACKOFF_MS,
};
use crate::{RemoteChunkSource, SessionEvent};
use mw_session::Outbox;
use mw_world::BlockRegistry;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

impl Worker {
    #[cfg(test)]
    pub(super) fn new(
        cfg: crate::RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        Self::over(cfg.open(), blocks, source, event_tx)
    }

    pub(super) fn over(
        (cfg, client): crate::config::Opened,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        let past = Instant::now() - Duration::from_secs(10);
        let real_addr = cfg.addr;
        Self {
            cfg,
            client: Arc::new(client),
            fetcher: None,
            polls: Default::default(),
            wildlife: Default::default(),
            actors: None,
            blocks,
            source,
            event_tx,
            outbox: Outbox::new(),
            srv_outbox: Outbox::new(),
            min_server_serial: 0,
            batch: None,
            queued_cmds: VecDeque::new(),
            in_flight: None,
            swings: attacks::Swings::default(),
            instance: None,
            collision: BTreeSet::new(),
            queued_srv_cmds: VecDeque::new(),
            queued_chests: VecDeque::new(),
            queued_machines: VecDeque::new(),
            vehicles: vehicles::State::default(),
            drops: super::drops::State::default(),
            queued_vault: None,
            quests: quest::Queue::default(),
            queued_inspect: None,
            pending_chat: VecDeque::new(),
            // 新客户端实例不能复用同一玩家在服务端去重缓冲中的旧编号。
            next_chat_id: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64
                | 1,
            chat_cursor: 0,
            loaded: BTreeSet::new(),
            barriers: HashMap::new(),
            views: HashMap::new(),
            bobber_chunks: BTreeSet::new(),
            cooldowns: HashMap::new(),
            server_chunk_center: None,
            chunk_update_seq: 0,
            pending_installs: HashMap::new(),
            refresh_start: 0,
            wild_rota: wild_rota::Rota::default(),
            sim_cap: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            spawn_vel: Arc::new([const { std::sync::atomic::AtomicU32::new(0) }; 3]),
            scene_op: Default::default(),
            presence: presence::Updates::default(),
            wardrobe: Default::default(),
            connected: false,
            attempt: 0,
            backoff_ms: INITIAL_BACKOFF_MS,
            next_retry_at: Some(Instant::now()),
            last_sync_at: past,
            last_chat_at: past,
            last_roster_at: past,
            last_inv_at: past,
            inv_rev: None,
            last_death_at: past,
            death_seen: death::DeathSeen::default(),
            decks: decks::Decks::default(),
            rejected: None,
            held: false,
            ops: Default::default(),
            flow: Default::default(),
            real_addr,
            netsim: None,
            relay: None,
            netsim_routed: Default::default(),
            last_netsim: mw_network::netsim::Config::default(),
            chunk_diag: Default::default(),
            inspect: Default::default(),
        }
    }
}
