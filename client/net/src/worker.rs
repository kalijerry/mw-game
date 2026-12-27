//! 后台联机工作线程：持有独立 `tokio` 运行时，调度状态机、区块同步与命令队列。

mod actors;
pub(crate) mod attacks;
mod cargo;
mod chat;
#[cfg(test)]
mod chat_tests;
mod chests;
#[cfg(test)]
mod chests_tests;
mod chunks;
#[cfg(test)]
mod chunks_tests;
mod death;
#[cfg(test)]
mod death_tests;
mod decks;
#[cfg(test)]
mod dim_tests;
mod dims;
mod fetcher;
mod helm;
mod inspect;
mod install;
mod inv;
mod machines;
#[cfg(test)]
mod machines_tests;
mod motions;
mod msg;
mod netsim;
mod op_records;
mod ops;
mod polls;
mod presence;
mod presence_dig;
mod presence_keepalive;
mod presence_meta;
mod presence_publish;
mod presence_push;
mod quest;
#[cfg(test)]
mod resync_tests;
mod run;
mod trace;
mod vault;
mod vehicles;
mod wild_rota;
mod wildlife;
mod writes;

pub(crate) use run::{run, Channels};

use crate::{
    ActorNameTable, PlanAsk, PredictionId, RemoteChunkSource, RemoteConfig, SessionCmd,
    SessionEvent, SessionState,
};
use mw_network::authority::{AuthorityCommand, ChatKind, LiveClient};
use mw_network::sync::View;
use mw_session::Outbox;
use mw_world::{BlockRegistry, ChunkPos, Coord};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::AtomicU64;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc as tokio_mpsc;

pub(crate) enum WorkerMsg {
    /// 末项是主线程发出时的时刻（毫秒）。
    SendCmd(PredictionId, SessionCmd, u64),
    /// 取任务书状态，可顺带执行一个操作。
    Quest {
        have: u64,
        command: Option<crate::QuestCommand>,
    },
    SendChat {
        serial: u64,
        kind: ChatKind,
        text: String,
    },
    SendServerCmd {
        serial: u64,
        line: String,
    },
    SetLoadedChunks {
        serial: u64,
        chunks: Vec<ChunkPos>,
        ack_seq: u64,
    },
    RefreshChunks(Vec<ChunkPos>),
    QueryChest([Coord; 3]),
    QueryMachine([Coord; 3]),
    QueryVault([Coord; 3], Option<PlanAsk>),
    QueryInspect(mw_optrace::history::HistoryTarget),
    EnableActors(
        usize,
        ActorNameTable,
        Vec<ChunkPos>,
        crate::actors::ActorFeed,
    ),
    SetActorChunks(Vec<ChunkPos>),
    DisableActors,
    Hold(bool),
    /// 立刻拉取一轮生物与环境快照，事件入队后通过通道通知。
    SyncWildlife(mpsc::Sender<()>),
    /// 立即触发一轮 `MWM2` 底座主线只读快照查询。
    QueryMainline,
    /// 先把已经交来的操作发完再断开。
    Finish,
    /// 弱网模拟开关或参数已变化。
    NetsimChanged,
    Reconnect,
    Disconnect,
}

const INITIAL_BACKOFF_MS: u64 = 500;
const MAX_BACKOFF_MS: u64 = 8_000;
const SYNC_INTERVAL: Duration = Duration::from_millis(250);
const CHAT_POLL_INTERVAL: Duration = Duration::from_millis(200);
const ROSTER_INTERVAL: Duration = Duration::from_secs(1);
const INV_INTERVAL: Duration = Duration::from_millis(250);
const CHUNK_COOLDOWN: Duration = Duration::from_secs(5);
const LOOP_TICK: Duration = Duration::from_millis(20);

/// 本轮收件时各队列的长度。分次发送时，后到的操作、指令和聊天留给下一批。
struct Batch {
    writes: usize,
    commands: usize,
    messages: usize,
}

struct Worker {
    cfg: RemoteConfig,
    client: Arc<LiveClient>,
    /// 主循环跑起来后才有；测试直接驱动时为空。
    fetcher: Option<fetcher::Fetcher>,
    polls: polls::Polls,
    wildlife: mw_network::authority::WildlifeClient,
    actors: Option<actors::Actors>,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    event_tx: mpsc::Sender<SessionEvent>,
    outbox: Outbox,
    batch: Option<Batch>,
    queued_cmds: VecDeque<(crate::PredictionId, AuthorityCommand)>,
    in_flight: Option<writes::Pending>,
    swings: attacks::Swings,
    instance: Option<[u8; 16]>,
    collision: BTreeSet<ChunkPos>,
    srv_outbox: Outbox,
    min_server_serial: u64,
    queued_srv_cmds: VecDeque<String>,
    queued_chests: VecDeque<[Coord; 3]>,
    queued_machines: VecDeque<[Coord; 3]>,
    vehicles: vehicles::State,
    queued_vault: Option<([Coord; 3], Option<crate::PlanAsk>)>,
    queued_inspect: Option<mw_optrace::history::HistoryTarget>,
    quests: quest::Queue,
    pending_chat: VecDeque<(u64, ChatKind, String)>,
    next_chat_id: u64,
    chat_cursor: u64,
    loaded: BTreeSet<ChunkPos>,
    /// 场景读取回复到了，但早于这个操作号的一律不装。
    barriers: HashMap<ChunkPos, u64>,
    views: HashMap<ChunkPos, View>,
    cooldowns: HashMap<ChunkPos, (Instant, chunks::CooldownKind)>,
    server_chunk_center: Option<ChunkPos>,
    chunk_update_seq: u64,
    pending_installs: HashMap<ChunkPos, u64>,
    refresh_start: usize,
    wild_rota: wild_rota::Rota,
    /// 握手收到的服务端模拟距离上限（0 表示尚未收到）。
    sim_cap: Arc<std::sync::atomic::AtomicU8>,
    spawn_vel: Arc<[std::sync::atomic::AtomicU32; 3]>,
    scene_op: Arc<AtomicU64>,
    presence: presence::Updates,
    connected: bool,
    attempt: u32,
    backoff_ms: u64,
    next_retry_at: Option<Instant>,
    last_sync_at: Instant,
    last_chat_at: Instant,
    last_roster_at: Instant,
    last_inv_at: Instant,
    inv_rev: Option<(u64, bool)>,
    last_death_at: Instant,
    death_seen: death::DeathSeen,
    decks: decks::Decks,
    rejected: Option<String>,
    /// 宿主暂停了：操作先留着不发，在场上报和区块同步照常。
    held: bool,
    ops: Arc<mw_optrace::OpLog>,
    flow: Arc<crate::flow::ChunkFlow>,
    /// 真实服务端地址（启用弱网代理时 `cfg.addr` 会改指本机回环代理）。
    real_addr: std::net::SocketAddr,
    /// 弱网模拟控制句柄。
    netsim: Option<mw_network::netsim::Control>,
    relay: Option<mw_network::netsim::Relay>,
    netsim_routed: Arc<std::sync::atomic::AtomicBool>,
    last_netsim: mw_network::netsim::Config,
    chunk_diag: Arc<crate::ChunkDiag>,
    inspect: crate::InspectFeed,
}

impl Worker {
    #[cfg(test)]
    fn new(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        Self::over(cfg.open(), blocks, source, event_tx)
    }

    fn over(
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
            swings: Default::default(),
            instance: None,
            collision: BTreeSet::new(),
            queued_srv_cmds: VecDeque::new(),
            queued_chests: VecDeque::new(),
            queued_machines: VecDeque::new(),
            vehicles: Default::default(),
            queued_vault: None,
            quests: Default::default(),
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
            cooldowns: HashMap::new(),
            server_chunk_center: None,
            chunk_update_seq: 0,
            pending_installs: HashMap::new(),
            refresh_start: 0,
            wild_rota: Default::default(),
            sim_cap: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            spawn_vel: Arc::new([const { std::sync::atomic::AtomicU32::new(0) }; 3]),
            scene_op: Default::default(),
            presence: Default::default(),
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
            death_seen: Default::default(),
            decks: Default::default(),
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

    fn emit(&self, ev: SessionEvent) {
        self.trace_reply(&ev);
        let _ = self.event_tx.send(ev);
    }
}
