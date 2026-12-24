//! 不开窗口接进程内服务：按桌面端的收发方式接会话，世界由调用方一拍一拍地推进。
//! 对照测试和自动代玩共用。窗口、背包界面和提示归调用方。

use crate::{apply_world, edit_cmd, Applied};
use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{
    Aboard, CommandFailure, LiftDir, LocalConfig, NetSession, PlayerPose, PredictionId,
    RemoteChunkSource, SessionEvent, SessionState,
};
use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_play::{DamageSource, RemoteCmd, Tell, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

mod query;
mod send;
mod vault;
mod view;
pub use vault::VaultReply;
mod receive;

/// 本机玩家的票据。服务只在进程内，不对外。
const TICKET: [u8; 32] = [7; 32];
/// 失败机器查询记录上限，防止长跑中无界增长。
const MAX_MACHINE_FAILED: usize = 64;

/// 一条命令的结论：没执行成时带原因。
pub type Outcome = Result<(), String>;

/// 一次死亡：死因和遗物箱位置。
pub type Died = (DamageSource, Option<BlockPos>);

/// 进程内服务和接着它的会话。
pub struct Headless {
    pub(crate) auth: Arc<AuthorityService>,
    session: NetSession,
    /// 已发出、还没有结论的命令，以及结论要怎么收尾。
    pub pending: BTreeMap<PredictionId, Tell>,
    /// 最近一次容器查询的回话，装进本机后取走。
    pub chest: Option<([Coord; 3], Vec<u8>)>,
    /// 最近一次机器查询的回话；里层 `None` 表示那里不是机器。
    pub machine: Option<([Coord; 3], Option<Vec<u8>>)>,
    /// 同一次收取里被后一份顶掉的机器内容。
    pub replaced: Vec<([Coord; 3], Option<Vec<u8>>)>,
    /// 失败了的机器查询坐标（去重且有上限），成功回话、取走或重查同坐标时清掉。
    pub machine_failed: BTreeSet<[Coord; 3]>,
    /// 有结论的命令，取走为止。
    pub outcomes: BTreeMap<PredictionId, Outcome>,
    /// 还没处理的死亡。
    pub died: Option<Died>,
    /// 连接断了的原因。
    pub lost: Option<String>,
    /// 已经装进背包的服务端背包份数。
    pub inventories: u64,
    /// 收到过几次砂床内容。
    pub beds: u64,
    /// 最近一次收到的本人路标。
    pub waypoints: Option<Vec<u8>>,
    /// 最近一次库网终端查询的回话，取走为止。
    pub vault: Option<VaultReply>,
    /// 服务端说给本人听的话，按到达顺序。
    pub told: Vec<String>,
    /// 斜杠指令的回执，按到达顺序：成败和原文。
    pub replies: Vec<(bool, String)>,
    /// 还没回话的容器查询数。
    pub chest_wait: u32,
    /// 服务端背包；还有命令在途时先不装，免得盖掉预测。
    inventory: Option<Vec<u8>>,
}

impl Headless {
    /// 用进程内服务打开 `dir` 里已经建好的世界，返回画面这边的游戏。
    /// `cheats` 决定能不能用作弊指令。
    pub fn open(dir: &Path, view: StreamConfig, cheats: bool) -> Result<(Self, VoxelGame), String> {
        Self::open_with(&Models::default(), dir, view, cheats)
    }

    /// 同 [`Self::open`]，画面按 `models` 装配；要出图的调用方用。
    pub fn open_with(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        cheats: bool,
    ) -> Result<(Self, VoxelGame), String> {
        let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
        let floor = meta.spawn.ok_or("world has no spawn point")?;
        let [x, y, z] = floor.map(|v| v as Coord);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let grants =
            AuthorityGrants::for_owner(&TICKET, "me", near.into()).map_err(|e| format!("{e:#}"))?;
        view::set_host(&grants, cheats, &view);
        let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))
            .map_err(|e| format!("{e:#}"))?;
        let packs = auth.requirements().clone();
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            models,
            source.clone(),
            Vec3::ZERO,
            view,
            mw_play::pack_config_from_requirements(&packs)?,
        )?;
        let config = LocalConfig {
            service: auth.clone(),
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(config, game.registry_arc(), source, wanted);
        let headless = Self {
            auth,
            session,
            pending: BTreeMap::new(),
            chest: None,
            machine: None,
            replaced: Vec::new(),
            machine_failed: BTreeSet::new(),
            outcomes: BTreeMap::new(),
            died: None,
            lost: None,
            inventory: None,
            inventories: 0,
            beds: 0,
            vault: None,
            told: Vec::new(),
            replies: Vec::new(),
            waypoints: None,
            chest_wait: 0,
        };
        Ok((headless, game))
    }
}
