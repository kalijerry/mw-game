//! 实时权威服务独占模拟线程的状态定义与启动装配。

pub(super) use self::dim_slot::{qualify, split_qualified, Built};
pub(crate) use self::dim_slot::{DimHandle, Pubs};
pub(super) use self::refresh::refresh_publications;
use super::chat_hub::ChatHub;
pub(super) use super::dispatch::{handle_request, SimRequest};
use super::srv_cmd_parse::ServerWorldState;
use super::terrain::{TerrainModule, TERRAIN_ID};
use super::{grants::AuthorityGrants, wildlife::Wildlife};
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_mod_drops::DROPS_ID;
use mw_runtime::{SavedPacks, World};
use mw_session::{PlayerId, Server as SessionServer};
use mw_world::{ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

pub(super) struct AuthorityState {
    pub(super) world: World,
    pub(super) wildlife: Wildlife,
    /// 选装玩法包宿主（农耕、畜牧、战斗）；计划里没有该包或未启用同名特性时为空。
    pub(super) farm: Option<super::farm::FarmServer>,
    pub(super) husbandry: Option<super::husbandry::HusbandryServer>,
    pub(super) combat: Option<super::combat::CombatServer>,
    pub(super) economy: Option<super::economy::EconomyServer>,
    pub(super) waypoints: Option<super::waypoints::WaypointsServer>,
    pub(super) claims: Option<super::claims::ClaimsServer>,
    /// 开服时注册的自定义玩法包，各维度共用。
    pub(super) custom: mw_packs::server::ServerPacks,
    /// 没装战斗包时，打生物的挥击冷却记在这里：玩家到节拍时刻。
    pub(super) custom_swings: BTreeMap<u64, u64>,
    /// 工厂线宿主（机器、电力、物流、结构）；计划里没有机器包或方块表缺机器方块时为空。
    pub(super) factory: Option<super::factory::FactoryHost>,
    /// 尚未落块或写入的额外维度延迟装配参数。
    factory_lazy: Option<dim_build::LazyFactory>,
    pub(super) spawn: Option<[i64; 3]>,
    resident: BTreeSet<ChunkPos>,
    evictable: evict::Evictable,
    residency: residency::ResidencyCache,
    last_in_window: BTreeMap<ChunkPos, u64>,
    force_loaded: BTreeSet<ChunkPos>,
    pub(super) presence: super::presence::Players,
    /// 调试器用的操作记录，和网络线程共用。
    pub(super) op_records: Arc<super::service::optrace::OpRecords>,
    /// 调试器用的状态检查与改动来源环形缓冲，和网络线程共用。
    pub(super) inspect_log: Arc<super::service::inspect::HistoryLog>,
    pub(super) players: super::players::Players,
    /// 箱子、体征与死亡通知、饮食状态，由宿主独占。
    pub(super) chests: super::chests::ChestHost,
    pub(super) vitals: super::vitals::VitalsHost,
    pub(super) diets: super::diet::DietHost,
    /// 权威世界种子（铭刻候选池唯一来源，不信任客户端传值）。
    pub(super) world_seed: u64,
    /// 历练防刷追踪器：玩家放置矿石标记与首次合成里程碑。
    pub(super) xp: mw_actions::enchant::XpTracker,
    /// 各玩家挖掘时的铭刻状态。
    pub(super) dig: std::collections::BTreeMap<u64, mw_actions::enchant::DigState>,
    pub(super) save_dir: std::path::PathBuf,
    pub(super) pack_history: SavedPacks,
    pub(super) sessions: SessionServer,
    /// 交接日志；测试宿主为空。
    pub(super) handoff: Option<super::handoff::HandoffLog>,
    pub(super) srv_sessions: SessionServer,
    pub(super) chat: ChatHub,
    /// 种子、生成器版本与预设，`/seed` 用。
    pub(super) world_info: (i64, u32, String),
    pub(super) news: super::news::NewsHost,
    pub(super) angling: super::fishing::Angling,
    pub(super) bells: super::bell::Bells,
    pub(super) armor_ench: super::command_enchant::armor::ArmorHost,
    pub(super) campfires: super::hand_use::campfire::Campfires,
    pub(super) casting: super::hand_use::casting::CastingHost,
    pub(super) area: super::area::AreaLog,
    pub(super) sculpt: super::sculpt::SculptHost,
    pub(super) srv_world: ServerWorldState,
    blocks: Arc<NameTable>,
    pub(super) items: Arc<NameTable>,
    pub(super) block_table: Arc<super::block_table::BlockTable>,
    /// 本服启动时冻结的只读物理注册表（与单机同源）。
    pub(super) physics: Arc<mw_physics::PhysicsRegistry>,
    /// 本服统一维度重力表（与单机同源，未登记维度回退主世界重力）。
    pub(super) gravity: mw_physics::GravityTable,
    /// 权威受力请求队列与目标验权表。
    pub(super) forces: super::forces::ForceHost,
    /// 宿主维护的每区块修订，每次地形改动加一，供客户端预期修订与操作核对。
    pub(super) chunk_revs: BTreeMap<[Coord; 3], u64>,
    pub(super) block_names: Vec<String>,
    pub(super) grants: AuthorityGrants,
    pub(super) dims: Arc<crate::dimension::DimGate>,
    /// 当前换进状态里运行的维度；主维度的字段平时就在状态里。
    pub(super) cur_dim: mw_worldgen::dimension::DimensionId,
    parked: BTreeMap<mw_worldgen::dimension::DimensionId, dim_slot::DimSlot>,
    pub(super) maker: Option<dim_new::Maker>,
    /// 额外维度定义里的出生点。
    pub(super) voyage: super::voyage_ledger::VoyageHost,
    /// 底座四幕主线权威状态（全局单份，不随额外维度切换而换出）。
    pub(super) mainline: super::mainline::MainlineHost,
    pub(super) dim_spawns: BTreeMap<mw_worldgen::dimension::DimensionId, [i64; 3]>,
    loaders: BTreeMap<mw_worldgen::dimension::DimensionId, Arc<super::service::loader::Loader>>,
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
    pub(super) load_tickets: super::load_tickets::TicketHost,
    pub(super) dwell: mw_world::DwellTracker,
    pub(super) circuit: super::circuit::CircuitHost,
    pub(super) decks: super::decks::Decks,
    pub(super) drop_field: super::drop_field::ServerDropField,
    pub(super) space_drops: super::drop_space::ServerSpaceDrops,
    pub(super) drop_sim_gate: mw_mod_drops::SimGate,
    pub(super) forced_sim_chunks: sim_range::ForcedSim,
    pub(super) sim_cache: sim_range::SimCache,
    publish_dirty: BTreeSet<ChunkPos>,
    published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    published_beams: beams::Beams,
    pub(super) active_players: BTreeMap<PlayerId, u64>,
    pub(super) sleepers: BTreeMap<PlayerId, super::life_sleep::Sleeper>,
    last_terrain_rev: u64,
    last_drops_rev: u64,
    pub(super) next_scene_rev: u64,
    encoded_chunks: u64,
    pub(super) drops_enabled: bool,
    pub(super) explicit_items: bool,
    pub(super) started: super::clock::Clock,
    /// 正在后台写盘的存档。
    pub(super) saving: super::boundary_bg::Saving,
    unreadable: mount::UnreadableReport,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
}

impl AuthorityState {
    /// 区域模式下让主维度的加载队列共用这份生成器和按列缓存的水色。
    pub(super) fn main_loader(&self) -> Option<Arc<super::service::loader::Loader>> {
        self.loaders
            .get(&mw_worldgen::dimension::DimensionId::main())
            .cloned()
    }
}

mod beams;
mod build;
mod build_post;
mod dim_build;
mod dim_new;
mod dim_slot;
mod dwell;
mod evict;
mod gravity;
mod mount;
mod refresh;
mod residency;
mod sim_range;
pub(super) use build::build_state;
pub(super) use mount::Mount;

#[cfg(test)]
mod dwell_tests;
#[cfg(test)]
mod evict_tests;
#[cfg(test)]
mod gravity_tests;
#[cfg(test)]
mod mount_tests;
#[cfg(test)]
mod residency_fast_tests;
#[cfg(test)]
mod residency_lru_tests;
#[cfg(test)]
mod residency_tests;
#[cfg(test)]
mod sim_range_tests;
#[cfg(test)]
mod sim_range_ticket_tests;
#[cfg(test)]
mod test_state;
