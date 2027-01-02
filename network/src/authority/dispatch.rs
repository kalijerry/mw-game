//! 权威模拟线程请求枚举与分发逻辑。
use super::boundary::save_boundary;
use super::chat::{ChatBatch, ChatKind, ChatSendAck};
use super::command::{AuthorityCommand, CommandReceipt};
use super::dim_route::{command_dim, issuer_dim};
use super::exec::execute_command;
use super::exec_srv::execute_server_command;
use super::roster::{roster_snapshot, RosterSnapshot};
use super::service::optrace;
use super::srv_cmd::{ServerCommand, ServerCommandReceipt};
use super::state::{refresh_publications, AuthorityState};
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_session::OpId;
use mw_world::ChunkPos;
use std::path::PathBuf;
use std::sync::mpsc;
use tokio::sync::oneshot;
mod respond_ops;
use respond_ops::respond;

pub(super) enum SimRequest {
    Mount(Box<super::state::Mount>),
    Read(super::recovery::Query),
    Presence(super::presence::Query),
    SubscribePlayers(super::presence::Subscribe),
    SetWardrobe(super::presence::SetWardrobe),
    WardrobeSnapshot(super::presence::SnapWardrobe),
    Wildlife {
        query: super::wildlife::Query,
        reply: oneshot::Sender<Result<Vec<u8>>>,
    },
    Tick(mpsc::Sender<Result<()>>),
    Stage(super::stage::Job),
    SettleVillageRaid {
        victory_seq: u64,
        victory_sim_ms: u64,
        snapshot: mw_combat::VillageRaidSnapshot,
        reply: mpsc::Sender<Result<bool>>,
    },
    Command {
        ticket: [u8; 32],
        op: OpId,
        scope: crate::dimension::DimScope,
        raw: Vec<u8>,
        cmd: AuthorityCommand,
        target: ChunkPos,
        reply: oneshot::Sender<Result<CommandReceipt>>,
    },
    ServerCommand {
        ticket: [u8; 32],
        op: OpId,
        raw_line: String,
        cmd: ServerCommand,
        reply: oneshot::Sender<Result<ServerCommandReceipt>>,
    },
    ChatSend {
        ticket: [u8; 32],
        msg_id: u64,
        kind: ChatKind,
        text: String,
        reply: oneshot::Sender<Result<ChatSendAck>>,
    },
    ChatPoll {
        ticket: [u8; 32],
        since_seq: u64,
        max_count: usize,
        reply: oneshot::Sender<Result<ChatBatch>>,
    },
    Save(PathBuf, mpsc::Sender<Result<()>>),
    SaveBehind(super::boundary_bg::Request),
    /// 后台存档写完了，附上是第几次。
    SaveWritten(u64),
    Backup(PathBuf, u64, usize, mpsc::Sender<Result<String>>),
    Placements(mpsc::Sender<Result<u64>>),
    ChainRules(mw_actions::chain::ChainRules),
    TakeSpilledFluids(mpsc::Sender<Result<Vec<super::factory::SpilledFluid>>>),
    Roster(mpsc::Sender<Result<RosterSnapshot>>),
    RosterQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<RosterSnapshot>>,
    },
    InvQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<super::inv_query::InvSnapshot>>,
    },
    DeathQuery {
        ticket: [u8; 32],
        after: u64,
        reply: oneshot::Sender<Result<(super::death_query::DeathNotice, String)>>,
    },
    ChestQuery {
        ticket: [u8; 32],
        pos: [Coord; 3],
        reply: oneshot::Sender<Result<super::chest_query::ChestSnapshot>>,
    },
    NearbyStockQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<Vec<(String, u32)>>>,
    },
    DropsQuery {
        ticket: [u8; 32],
        ask: super::drops_query::DropAsk,
        reply: oneshot::Sender<Result<super::drops_query::DropFrame>>,
    },
    FactoryQuery {
        ticket: [u8; 32],
        pos: [Coord; 3],
        reply: oneshot::Sender<Result<super::factory_query::MachineSnapshot>>,
    },
    InspectQuery {
        ticket: [u8; 32],
        target: mw_optrace::history::HistoryTarget,
        reply: oneshot::Sender<Result<Option<mw_optrace::history::InspectSnapshot>>>,
    },
    VaultQuery(super::vault_query::Query),
    CargoQuery(super::cargo_query::Query),
    DecksQuery(super::decks_query::Query),
    VehicleQuery(super::vehicle_query::Query),
    Far(super::far_stream::Query),
    FarWatch(super::far_stream::Watch),
    Steer(super::vehicle_query::helm::Steer),
    GunQuery(super::gun_query::Query),
    MotionQuery(super::motion_query::Query),
    Quest {
        ticket: [u8; 32],
        have: u64,
        command: Option<mw_packs::quests::Command>,
        reply: oneshot::Sender<Result<mw_packs::quests::Snapshot>>,
    },
    MainlineQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<
            Result<(
                mw_mainline::MainlineHudSnapshot,
                Option<mw_mainline::MainlineVictorySummary>,
            )>,
        >,
    },
    Watch(super::news::Watch),
}

pub(super) fn handle_request(st: &mut AuthorityState, req: SimRequest) {
    let changes = matches!(
        req,
        SimRequest::Tick(_)
            | SimRequest::Command { .. }
            | SimRequest::ServerCommand { .. }
            | SimRequest::ChatSend { .. }
    );
    respond(st, req);
    if changes {
        super::news::tell_all(st);
    }
}
