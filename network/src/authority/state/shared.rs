//! 权威模拟的跨维度状态。分组只划分字段职责，仍由同一模拟线程持有和提交。
use super::{dim_new, dim_slot, mount};
use crate::authority::{chat_hub::ChatHub, srv_cmd_parse::ServerWorldState};
use mw_runtime::SavedPacks;
use mw_session::{Config as SessionConfig, PlayerId, Server as SessionServer};
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 全服装配的玩法包及其状态。
pub(in crate::authority) struct PackHost {
    pub(in crate::authority) economy: Option<crate::authority::economy::EconomyServer>,
    pub(in crate::authority) waypoints: Option<crate::authority::waypoints::WaypointsServer>,
    pub(in crate::authority) claims: Option<crate::authority::claims::ClaimsServer>,
    /// 开服时注册的自定义玩法包，各维度共用。
    pub(in crate::authority) custom: mw_packs::server::ServerPacks,
    /// 没装战斗包时，打生物的挥击冷却记在这里：玩家到节拍时刻。
    pub(in crate::authority) custom_swings: BTreeMap<u64, u64>,
}

/// 与网络线程共享的操作记录和调试历史。
#[derive(Default)]
pub(in crate::authority) struct Observability {
    /// 调试器用的操作记录，和网络线程共用。
    pub(in crate::authority) op_records: Arc<crate::authority::service::optrace::OpRecords>,
    /// 调试器用的状态检查与改动来源环形缓冲，和网络线程共用。
    pub(in crate::authority) inspect_log: Arc<crate::authority::service::inspect::HistoryLog>,
}

/// 玩家体征、睡眠和装备效果。
pub(in crate::authority) struct PlayerLife {
    /// 体征与死亡通知、饮食状态，由宿主独占。
    pub(in crate::authority) vitals: crate::authority::vitals::VitalsHost,
    pub(in crate::authority) diets: crate::authority::diet::DietHost,
    /// 历练防刷追踪器：玩家放置矿石标记与首次合成里程碑。
    pub(in crate::authority) xp: mw_actions::enchant::XpTracker,
    /// 各玩家挖掘时的铭刻状态。
    pub(in crate::authority) dig: BTreeMap<u64, mw_actions::enchant::DigState>,
    pub(in crate::authority) armor_ench: crate::authority::command_enchant::armor::ArmorHost,
    pub(in crate::authority) sleepers: crate::authority::life_sleep::SleepHost,
}

/// 存档、交接日志和异步保存进度。
pub(in crate::authority) struct Persistence {
    pub(in crate::authority) save_dir: std::path::PathBuf,
    pub(in crate::authority) pack_history: SavedPacks,
    /// 交接日志；测试宿主为空。
    pub(in crate::authority) handoff: Option<crate::authority::handoff::HandoffLog>,
    /// 正在后台写盘的存档。
    pub(in crate::authority) saving: crate::authority::boundary_bg::Saving,
    /// 复用已校验的代文件存储，避免每次自动存档重新扫描并校验全部状态域。
    pub(in crate::authority) store: Option<(std::path::PathBuf, mw_save::DirStore)>,
    pub(super) unreadable: mount::UnreadableReport,
}

pub(super) fn persistence(
    save_dir: std::path::PathBuf,
    pack_history: SavedPacks,
    handoff: crate::authority::handoff::HandoffLog,
    store: &mw_save::DirStore,
) -> Persistence {
    let cached = store
        .try_clone_writable()
        .ok()
        .map(|s| (save_dir.clone(), s));
    Persistence {
        save_dir,
        pack_history,
        handoff: Some(handoff),
        saving: Default::default(),
        store: cached,
        unreadable: Default::default(),
    }
}

/// 玩家与管理命令的会话账本、在线记录及消息。
pub(in crate::authority) struct Sessions {
    pub(in crate::authority) sessions: SessionServer,
    pub(in crate::authority) srv_sessions: SessionServer,
    pub(in crate::authority) active_players: BTreeMap<PlayerId, u64>,
    pub(in crate::authority) chat: ChatHub,
    /// 已经向大家报过在线的玩家。
    pub(in crate::authority) announced: std::collections::BTreeSet<u64>,
    pub(in crate::authority) news: crate::authority::news::NewsHost,
    pub(in crate::authority) next_scene_rev: u64,
}

/// 世界元数据、管理命令状态与开服时钟。
pub(in crate::authority) struct ServerWorld {
    pub(in crate::authority) spawn: Option<[i64; 3]>,
    /// 主世界虚空阈值（格）；圣所维度固定使用默认阈值。
    pub(in crate::authority) void_y: f32,
    /// 权威世界种子（铭刻候选池唯一来源，不信任客户端传值）。
    pub(in crate::authority) world_seed: u64,
    /// 种子、生成器版本与预设，`/seed` 用。
    pub(in crate::authority) world_info: (i64, u32, String),
    /// 固定区块模式没有主维度加载器，独立保留聚落选址用的高度源。
    pub(in crate::authority) fixed_mountains: Option<Arc<dyn mw_worldgen::terrain::HeightSource>>,
    pub(in crate::authority) srv_world: ServerWorldState,
    pub(in crate::authority) started: crate::authority::clock::Clock,
}

/// 全服共用的物品交互与建造工具。
pub(in crate::authority) struct Interactions {
    pub(in crate::authority) bells: crate::authority::bell::Bells,
    pub(in crate::authority) campfires: crate::authority::hand_use::campfire::Campfires,
    pub(in crate::authority) casting: crate::authority::hand_use::casting::CastingHost,
    pub(in crate::authority) omni: crate::authority::hand_use::omni::OmniHost,
    pub(in crate::authority) area: crate::authority::area::AreaLog,
    pub(in crate::authority) sculpt: crate::authority::sculpt::SculptHost,
    pub(in crate::authority) angling: crate::authority::fishing::Angling,
    pub(in crate::authority) relink: crate::authority::hand_use::realm_relink::RelinkHost,
    pub(in crate::authority) brewing: crate::authority::hand_use::brewing::BrewingHost,
    pub(in crate::authority) cauldrons: crate::authority::hand_use::cauldron::CauldronHost,
    pub(in crate::authority) potion_clouds:
        crate::authority::life_tick::potion_cloud::PotionCloudHost,
    pub(in crate::authority) cartography: crate::authority::hand_use::cartography::CartographyHost,
}

/// 全服共用的方块与物品表和装配标记。
pub(in crate::authority) struct Catalog {
    pub(in crate::authority) block_table: Arc<crate::authority::block_table::BlockTable>,
    pub(in crate::authority) block_names: Vec<String>,
    pub(super) blocks: Arc<NameTable>,
    pub(in crate::authority) items: Arc<NameTable>,
    pub(in crate::authority) drops_enabled: bool,
    pub(in crate::authority) explicit_items: bool,
    /// 各维度共用的只读整机外形表（仅启用战斗包时构建一次）。
    pub(in crate::authority) combat_hulls: Option<Arc<crate::authority::block_table::WalkDefs>>,
    /// 各维度共用的只读物理方块定义表（按需构建一次）。
    pub(in crate::authority) physics_blocks: Option<Arc<crate::authority::wildlife::PhysicsBlocks>>,
    /// 各维度共用的只读载具方块定义表（含玩法包方块，按需构建一次）。
    pub(in crate::authority) deck_blocks: Option<Arc<crate::authority::wildlife::PhysicsBlocks>>,
    /// 各维度共用的只读纯底座生态方块属性表（按需构建一次）。
    pub(in crate::authority) ecology_flags:
        Option<Arc<[crate::authority::wildlife::ecology::CellFlags]>>,
}

/// 全服物理配置和受力请求。
pub(in crate::authority) struct Motion {
    /// 本服启动时冻结的只读物理注册表（与单机同源）。
    pub(in crate::authority) physics: Arc<mw_physics::PhysicsRegistry>,
    /// 本服统一维度重力表（与单机同源，未登记维度回退主世界重力）。
    pub(in crate::authority) gravity: mw_physics::GravityTable,
    /// 权威受力请求队列与目标验权表。
    pub(in crate::authority) forces: crate::authority::forces::ForceHost,
}

/// 维度路由、停放实例和区块驻留。
pub(in crate::authority) struct Dimensions {
    /// 当前换进状态里运行的维度；主维度的字段平时就在 `dim` 里。
    pub(in crate::authority) cur_dim: mw_worldgen::dimension::DimensionId,
    pub(in crate::authority) dims: Arc<crate::dimension::DimGate>,
    pub(in crate::authority) parked:
        BTreeMap<mw_worldgen::dimension::DimensionId, dim_slot::DimensionState>,
    pub(in crate::authority) maker: Option<dim_new::Maker>,
    /// 额外维度定义里的出生点。
    pub(in crate::authority) dim_spawns: BTreeMap<mw_worldgen::dimension::DimensionId, [i64; 3]>,
    pub(super) loaders: BTreeMap<
        mw_worldgen::dimension::DimensionId,
        Arc<crate::authority::service::loader::Loader>,
    >,
    pub(in crate::authority) dwell: mw_world::DwellTracker,
}

/// 跨维度的远航、补给和任务进度。
pub(in crate::authority) struct Progression {
    pub(in crate::authority) voyage: crate::authority::voyage_ledger::VoyageHost,
    pub(in crate::authority) supply: crate::authority::supply::SupplyHost,
    /// 底座四幕主线权威状态（全局单份，不随额外维度切换而换出）。
    pub(in crate::authority) mainline: crate::authority::mainline::MainlineHost,
    pub(in crate::authority) quest: crate::authority::quest::QuestHost,
}

impl Interactions {
    /// 打开全服共用的物品交互与建造工具持久化状态。
    pub(super) fn open(
        store: &mut impl mw_save::StateStore,
        seed: i64,
        default_preset: bool,
    ) -> anyhow::Result<Self> {
        use crate::authority::hand_use::{cartography, casting, omni, realm_relink};
        Ok(Self {
            bells: Default::default(),
            campfires: crate::authority::hand_use::campfire::Campfires::open(store)?,
            casting: casting::CastingHost::open(store)?,
            omni: omni::OmniHost::open(store)?,
            area: crate::authority::area::AreaLog::open(store)?,
            sculpt: Default::default(),
            angling: crate::authority::fishing::Angling::open(seed, default_preset, store)?,
            relink: realm_relink::RelinkHost::open(store)?,
            cartography: cartography::CartographyHost::open(store)?,
            brewing: crate::authority::hand_use::brewing::BrewingHost::open(store)?,
            cauldrons: crate::authority::hand_use::cauldron::CauldronHost::open(store)?,
            potion_clouds: Default::default(),
        })
    }
}

impl Sessions {
    /// 先按原顺序在共享回执账本中注册两个独立的操作号空间。
    pub(super) fn new(ledger: &Arc<mw_session::ReceiptLedger>, initial_revision: u64) -> Self {
        Self {
            sessions: SessionServer::with_ledger(SessionConfig::default(), Arc::clone(ledger), 1),
            srv_sessions: SessionServer::with_ledger(
                SessionConfig::default(),
                Arc::clone(ledger),
                1,
            ),
            active_players: BTreeMap::new(),
            chat: ChatHub::default(),
            announced: Default::default(),
            news: Default::default(),
            next_scene_rev: initial_revision.saturating_add(1),
        }
    }

    /// 只有读回完整世界时才恢复两套会话，二者沿用同一份回执账本。
    pub(super) fn restore(
        &mut self,
        store: &mut impl mw_save::StateStore,
        ledger: Arc<mw_session::ReceiptLedger>,
    ) -> anyhow::Result<()> {
        use anyhow::anyhow;
        if let Some(bytes) = store.read_state("authority-sessions")? {
            self.sessions =
                SessionServer::restore_in(SessionConfig::default(), &bytes, Arc::clone(&ledger), 1)
                    .map_err(|e| anyhow!("authority session restore {e:?}"))?;
        }
        if let Some(bytes) = store.read_state("authority-server-cmds")? {
            self.srv_sessions =
                SessionServer::restore_in(SessionConfig::default(), &bytes, ledger, 1)
                    .map_err(|e| anyhow!("authority server command restore {e:?}"))?;
        }
        Ok(())
    }
}
