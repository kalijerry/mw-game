//! 客户端联机会话门面：在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口。

mod actors;
mod chunk_diag;
mod config;
mod flow;
mod inspect_feed;
mod signin;
mod source;
mod state;
mod trail;
mod worker;

pub use chunk_diag::ChunkDiag;
pub use config::{negotiate_server_packs, LocalConfig, RemoteConfig};
pub use flow::ChunkStats;
pub use inspect_feed::{InspectFeed, InspectView};
pub use mw_network::authority::{
    Aboard, ArmorList, CargoMark, DeckChange, DeckList, DigList, DigMark, FarLand, FrameStamp,
    HandUse, LiftDir, MotionMode, MotionState, MoveMeta, PlayerPose, VisiblePlayer,
};
pub use mw_network::authority::{
    AuthorityCommand, ChatKind, CommandReceipt, HandshakeReply, PackRequirements, RequiredPack,
    RequirementMismatch, SemVer, ServerCommandOutcome, ServerCommandReceipt, ENGINE_VERSION,
    LOOK_NONE,
};
pub use mw_network::authority::{HelmAsk, HelmTell, Motion, VehicleAsk, VehicleFrame, MAX_MOTIONS};
pub use mw_network::authority::{
    MainlineHudSnapshot, MainlineVictorySummary, MapRules, WildlifeView,
};
pub use mw_network::dimension::DimScope;
pub use mw_network::netsim;
pub use mw_network::sync::SceneDrop;
pub use mw_network::traffic::{Tally, Traffic};
pub use mw_network::{trust::Trust, Mode, Transport};
pub use mw_optrace as optrace;
pub use mw_session::{OpId, PlayerId};
use mw_world::{BlockRegistry, Chunk, ChunkPos, Coord};
pub use signin::{
    check_build, check_token, server_fingerprint, sign_in, AuthError, Kind, Request, SignInError,
};
pub use source::RemoteChunkSource;
pub use state::{PlayerInfo, SessionState};
pub use trail::Correction;

pub use actors::{ActorNameTable, ActorSnapshot, ActorStatus, TrackedActor, MAX_ACTOR_CHUNKS};

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use tokio::sync::mpsc as tokio_mpsc;

mod cmd;
mod cmd_craft;
#[cfg(test)]
mod cmd_craft_tests;
mod cmd_life;
#[cfg(test)]
mod cmd_life_tests;
#[cfg(test)]
mod cmd_tests;
pub use cmd::SessionCmd;
pub use cmd_craft::ChainCraftCmd;
pub use mw_network::authority::{Carried, DraftNames, GearOp};
pub use mw_network::authority::{
    PlanAsk, RemoteLine, RemotePlan, TerminalView, VaultOp, MAX_ORDER_QTY, VAULT_CURSOR,
};
pub use mw_network::authority::{
    RemoteCabinet, RemoteCard, RemoteDisk, RemoteNamed, RemotePage, RemoteProvider,
};
/// 一次存取最多的件数。
pub const MAX_MOVE_QTY: u32 = mw_network::authority::MAX_MOVE_QTY;

mod event;
mod session_craft;
mod session_life;
mod session_move;
mod session_open;
mod session_trace;
mod session_vehicle;
pub use event::{CommandFailure, PredictionId, SessionEvent};

pub(crate) use worker::WorkerMsg;

/// 面向主线程的无阻塞联机会话句柄。
pub struct NetSession {
    source: Arc<RemoteChunkSource>,
    pose: tokio::sync::watch::Sender<(u64, Option<PlayerPose>)>,
    dig: tokio::sync::watch::Sender<Option<DigMark>>,
    walk: session_move::Walk,
    vehicles: tokio::sync::watch::Sender<Option<VehicleAsk>>,
    helm: tokio::sync::watch::Sender<Option<HelmAsk>>,
    motions: tokio::sync::watch::Sender<Vec<[Coord; 3]>>,
    spawn_serial: AtomicU64,
    chunk_update_seq: AtomicU64,
    cmd_tx: tokio_mpsc::UnboundedSender<WorkerMsg>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    actors: actors::ActorFeed,
    worker: Option<JoinHandle<()>>,
    prediction: AtomicU64,
    ops: Arc<optrace::OpLog>,
    traffic: Arc<OnceLock<Arc<Traffic>>>,
    flow: Arc<flow::ChunkFlow>,
    chunk_diag: Arc<ChunkDiag>,
    inspect: InspectFeed,
    sim_cap: Arc<AtomicU8>,
    spawn_vel: Arc<[std::sync::atomic::AtomicU32; 3]>,
    netsim_routed: Arc<std::sync::atomic::AtomicBool>,
}

impl NetSession {
    /// 获取可注入 `VoxelGame::open_remote` 的远程区块源句柄。
    pub fn chunk_source(&self) -> Arc<RemoteChunkSource> {
        Arc::clone(&self.source)
    }

    /// 收发统计，供开发者工具取用。后台线程还没建好会话时为 `None`。
    pub fn traffic(&self) -> Option<Arc<Traffic>> {
        self.traffic.get().cloned()
    }

    /// 区块收发计数，供开发者工具取用。
    pub fn chunk_stats(&self) -> ChunkStats {
        self.flow.snapshot()
    }

    /// 当前会话是否已经接入本机弱网模拟转发代理。
    pub fn netsim_routed(&self) -> bool {
        self.netsim_routed.load(Ordering::Relaxed)
    }

    /// 通知后台工作线程弱网模拟开关或参数已变化（必要时接入代理并立即重测延迟）。
    pub fn notify_netsim_changed(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::NetsimChanged);
    }

    /// 获取客户端区块流水线诊断句柄。
    pub fn chunk_diag(&self) -> &Arc<ChunkDiag> {
        &self.chunk_diag
    }

    /// 开关客户端区块流水线诊断记录（默认关闭）。
    pub fn set_chunk_diag_enabled(&self, on: bool) {
        self.chunk_diag.set_enabled(on);
    }

    /// 导出客户端网络侧的区块流水线快照（附带 `ChunkFlow` 与 `Traffic` 计数）。
    pub fn chunk_diag_snapshot(
        &self,
        center: ChunkPos,
        radius_h: u32,
        radius_v: u32,
    ) -> optrace::chunks::ChunkCapture {
        let traffic = self.traffic.get().map(Arc::as_ref);
        self.chunk_diag
            .snapshot_with(center, radius_h, radius_v, &self.flow, traffic)
    }

    /// 进服握手同步的服务端模拟距离上限（水平半径，区块）；未收到握手前为 `None`。
    pub fn server_sim_distance(&self) -> Option<u8> {
        let cap = self.sim_cap.load(Ordering::Relaxed);
        (cap > 0).then_some(cap)
    }

    /// 最近一次入场响应携带的服务端恢复相对速度（格/秒）。
    pub fn spawn_velocity(&self) -> [f32; 3] {
        [
            f32::from_bits(self.spawn_vel[0].load(Ordering::Relaxed)),
            f32::from_bits(self.spawn_vel[1].load(Ordering::Relaxed)),
            f32::from_bits(self.spawn_vel[2].load(Ordering::Relaxed)),
        ]
    }

    /// 设置本机当前正在挖掘的方块与裂纹阶段；停挖或挖完时传 `None`。
    pub fn set_dig(&self, dig: Option<DigMark>) {
        self.dig
            .send_if_modified(|now| std::mem::replace(now, dig) != dig);
    }

    /// 异步发送一条普通聊天消息至服务端广播通道。
    pub fn send_chat(&self, text: impl Into<String>) {
        self.send_chat_with_kind(ChatKind::Say, text);
    }

    /// 异步发送指定类别（发言或 `/me` 动作）的聊天消息至服务端广播通道。
    pub fn send_chat_with_kind(&self, kind: ChatKind, text: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendChat {
            serial: self.spawn_serial.load(Ordering::Relaxed),
            kind,
            text: text.into(),
        });
    }

    /// 异步提交一条服务端斜杠命令（如 `"/setblock 1 2 3 base:stone"`），由服务端逐项鉴权执行。
    pub fn send_server_command(&self, line: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendServerCmd {
            serial: self.spawn_serial.load(Ordering::Relaxed),
            line: line.into(),
        });
    }

    /// 异步查询某坐标处容器的权威内容，结果以 [`SessionEvent::ChestContents`] 或
    /// [`SessionEvent::ChestQueryFailed`] 回到 [`Self::poll_events`]。坐标须在已授权区块内。
    pub fn query_chest(&self, pos: [Coord; 3]) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryChest(pos));
    }

    /// 异步查询某坐标处机器的权威窗口内容，结果以 [`SessionEvent::MachineContents`] 或
    /// [`SessionEvent::MachineQueryFailed`] 回到 [`Self::poll_events`]。坐标须在已授权区块内。
    pub fn query_machine(&self, pos: [Coord; 3]) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryMachine(pos));
    }

    /// 异步查询某坐标处库网终端的内容，结果以 [`SessionEvent::VaultContents`] 或
    /// [`SessionEvent::VaultQueryFailed`] 回到 [`Self::poll_events`]。只保留最新一次请求。
    /// `plan` 要求服务端顺带算一份下单计划。
    pub fn query_vault(&self, pos: [Coord; 3], plan: Option<PlanAsk>) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryVault(pos, plan));
    }

    /// 同步客户端当前已加载区块集合，供后台轮询增量更新。
    pub fn set_loaded_chunks(&self, chunks: Vec<ChunkPos>) {
        let ack_seq = self.chunk_update_seq.load(Ordering::Relaxed);
        let _ = self
            .cmd_tx
            .send(WorkerMsg::SetLoadedChunks { chunks, ack_seq });
    }

    /// 非阻塞排空当前所有已到达的联机事件。
    pub fn poll_events(&self) -> Vec<SessionEvent> {
        let Ok(rx) = self.event_rx.lock() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(mut ev) = rx.try_recv() {
            self.track_walk(&mut ev);
            self.note_delivered(&ev);
            match &ev {
                SessionEvent::Spawn { .. } => {
                    self.spawn_serial.fetch_add(1, Ordering::Relaxed);
                }
                SessionEvent::ChunkUpdated { .. } => {
                    self.chunk_update_seq.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
            out.push(ev);
        }
        out
    }

    /// 主动重置退避并立即重新连接服务端。
    pub fn reconnect(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::Reconnect);
    }

    /// 主动断开会话并停止后台工作线程。
    pub fn disconnect(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::Disconnect);
    }

    /// 暂停或继续发操作。暂停之前交来的先发完，之后的挖放、命令和聊天按先后留在本机，继续后再发；
    /// 在场上报和区块同步照常。只在服务也由本机暂停时用。
    pub fn hold(&self, held: bool) {
        let _ = self.cmd_tx.send(WorkerMsg::Hold(held));
    }

    /// 立刻拉取一轮最新的生物与环境快照，并在事件入队后通知返回的接收端。
    /// 若已有旧查询在途，会等旧查询结束再补发一轮新查询；未连接或会话结束时立即通知。
    pub fn sync_wildlife_now(&self) -> mpsc::Receiver<()> {
        let (tx, rx) = mpsc::channel();
        if self
            .cmd_tx
            .send(WorkerMsg::SyncWildlife(tx.clone()))
            .is_err()
        {
            let _ = tx.send(());
        }
        rx
    }

    /// 把已经交来的操作发完，断开会话，等后台工作线程退出。没连着时操作作废。
    ///
    /// 会等请求往返，只在服务也在本机时用。
    pub fn close(mut self) {
        let _ = self.cmd_tx.send(WorkerMsg::Hold(false));
        let _ = self.cmd_tx.send(WorkerMsg::Finish);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for NetSession {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WorkerMsg::Disconnect);
    }
}
