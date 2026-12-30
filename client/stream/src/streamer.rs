//! 区块流式加载：玩家周围的区块在工作线程生成和网格化，主线程只做放入世界、
//! 光照和结果收取。输出是渲染器能直接上传的 [`ChunkMesh`] 与待移除的区块键。

pub use crate::config::StreamConfig;
use crate::pool::Pool;
pub use diag::{ChunkStageInfo, StreamChunkStage, StreamDiagEvent};
use mw_coord::Coord;
use mw_scene::voxel::{lamps::Lamp, ChunkMesh, MeshPart};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, ChunkLoader, ChunkMesher, ChunkPos, ChunkSource, RegionLight,
    World,
};
pub use report::{QueuePeaks, StreamStats, StreamTimings, StreamUpdate, WaitStats};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
mod update;

enum Msg {
    Generated(ChunkPos, Option<Chunk>),
    Lit {
        pos: ChunkPos,
        serial: u64,
        region: Box<RegionLight>,
    },
    Meshed {
        pos: ChunkPos,
        serial: u64,
        interactive: bool,
        source: Weak<Chunk>,
        opaque: MeshPart,
        translucent: MeshPart,
        lamps: Vec<Lamp>,
    },
}

type Registry = Arc<dyn BlockRegistry + Send + Sync>;
/// 逻辑贴图编号到渲染器驻留槽位的映射。
pub type SlotMap = Arc<dyn Fn(u32) -> u16 + Send + Sync>;

pub struct ChunkStreamer {
    world: World,
    registry: Registry,
    slots: SlotMap,
    source: Arc<dyn ChunkSource + Send + Sync>,
    mesher: Arc<dyn ChunkMesher + Send + Sync>,
    cfg: StreamConfig,
    loader: ChunkLoader,
    pool: Pool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    generating: HashSet<ChunkPos>,
    arrived: VecDeque<(ChunkPos, Chunk)>,
    wanting_mesh: mesh_queue::MeshQueue,
    interactive_dirty: HashSet<ChunkPos>,
    waiting_light: light_wait::LightWait,
    light_hints: light_jobs::LightHints,
    light_resume: usize,
    latest: HashMap<ChunkPos, u64>,
    /// 每个区块现有（或在途、即将建）的网格的合并步长，1 为细网格。
    mesh_step: HashMap<ChunkPos, i32>,
    /// 只影响画面的附加画法（蓬松树叶、装饰草）的范围与各区块现状。
    finishes: finishes::Finishes,
    meshing: usize,
    lighting: HashMap<ChunkPos, u64>,
    light_busy: light_busy::LightBusy,
    /// 最近派发的网格用过估光，精确光写回时不能只按新旧边界判断。
    estimated_mesh: HashSet<ChunkPos>,
    uploads: uploads::UploadQueue,
    live: HashSet<ChunkPos>,
    revoked: Vec<[Coord; 3]>,
    serial: u64,
    center: ChunkPos,
    facing: [f32; 2],
    /// 快速移动时加载优先点相对中心的偏移（区块），见 [`Self::set_motion`]。
    lead: [i32; 3],
    /// 上次检查网格步长时的中心区块。
    tiered_at: ChunkPos,
    /// 上次规划时的中心区块，和规划节流。
    planned_at: ChunkPos,
    /// 兼容 `set_view`：创建时未配置分环的工具始终用完整网格。
    initially_tiered: bool,
    /// 上次核对步长后改过分环，清空分环也要核对一次。
    lod_changed: bool,
    load_offsets: Vec<[i32; 3]>,
    offset_cache: motion::OffsetCache,
    #[cfg(test)]
    geometry_builds: usize,
    offsets_radii: (i32, i32),
    offsets_lead: [i32; 3],
    load_cursor: usize,
    plan_gate: budget::PlanGate,
    /// 本次规划仍待卸载的远区块，按规划顺序交还。
    pending_unload: VecDeque<ChunkPos>,
    /// 视距外跳过的网格任务，折返或改视距后还需要重新检查。
    deferred_mesh: HashSet<ChunkPos>,
    /// 卸载时仍在场的边界邻块。相邻区块分帧移出也只补一次光。
    boundary_light: HashSet<ChunkPos>,
    depth: depth::Depth,
    watch: watch::Watch,
    tickets: tickets::Tickets,
    groups: group::Groups,
    timings: StreamTimings,
    metrics: metrics::StreamMetrics,
    worker_ns: Arc<[AtomicU64; 6]>,
    diag: diag::ChunkTracker,
    pub(crate) clean_cache: crate::clean_cache::CacheSlot,
}

impl ChunkStreamer {
    pub fn new(
        source: Arc<dyn ChunkSource + Send + Sync>,
        registry: Registry,
        mesher: Arc<dyn ChunkMesher + Send + Sync>,
        mut cfg: StreamConfig,
    ) -> Self {
        let pool = Pool::new(cfg.threads);
        cfg.threads = pool.threads();
        let (tx, rx) = channel();
        let initially_tiered = !cfg.lod.is_empty();
        let offsets_radii = (cfg.radius_h, cfg.radius_v);
        let load_offsets = ChunkLoader::sorted_offsets(offsets_radii.0, offsets_radii.1);
        let clean_cache = crate::clean_cache::CacheSlot::new(cfg.clean_cache_bytes, &*registry);
        ChunkStreamer {
            world: World::new(),
            registry,
            slots: Arc::new(mw_scene::voxel::world_mesh::narrow_slot),
            source,
            mesher,
            loader: ChunkLoader::new(cfg.radius_h, cfg.radius_v),
            pool,
            cfg,
            tx,
            rx,
            generating: HashSet::new(),
            arrived: VecDeque::new(),
            wanting_mesh: mesh_queue::MeshQueue::new(ChunkPos::new(0, 0, 0)),
            interactive_dirty: HashSet::new(),
            waiting_light: light_wait::LightWait::default(),
            light_hints: light_jobs::LightHints::default(),
            light_resume: 0,
            latest: HashMap::new(),
            mesh_step: HashMap::new(),
            finishes: finishes::Finishes::default(),
            meshing: 0,
            lighting: HashMap::new(),
            light_busy: light_busy::LightBusy::default(),
            estimated_mesh: HashSet::new(),
            uploads: uploads::UploadQueue::default(),
            live: HashSet::new(),
            revoked: Vec::new(),
            serial: 0,
            center: ChunkPos::new(0, 0, 0),
            facing: [0.; 2],
            lead: [0; 3],
            tiered_at: ChunkPos::new(Coord::MIN, 0, 0),
            planned_at: ChunkPos::new(Coord::MIN, 0, 0),
            initially_tiered,
            lod_changed: false,
            load_offsets,
            offset_cache: motion::OffsetCache::default(),
            #[cfg(test)]
            geometry_builds: 1,
            offsets_radii,
            offsets_lead: [0; 3],
            load_cursor: 0,
            plan_gate: budget::PlanGate::default(),
            pending_unload: VecDeque::new(),
            deferred_mesh: HashSet::new(),
            boundary_light: HashSet::new(),
            depth: depth::Depth::default(),
            watch: watch::Watch::default(),
            tickets: tickets::Tickets::default(),
            groups: group::Groups::default(),
            timings: StreamTimings::default(),
            metrics: metrics::StreamMetrics::default(),
            worker_ns: Arc::default(),
            diag: diag::ChunkTracker::default(),
            clean_cache,
        }
    }

    /// 换渲染器的槽位映射，默认把编号截成 16 位。
    pub fn with_slots(mut self, slots: SlotMap) -> Self {
        self.slots = slots;
        self
    }

    /// 当前水平加载半径（区块）。
    pub fn view_radius(&self) -> i32 {
        self.cfg.radius_h
    }

    /// 水平与垂直加载半径（区块）。
    pub fn view_radii(&self) -> (i32, i32) {
        (self.cfg.radius_h, self.cfg.radius_v)
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// 这个区块是不是已经由真方块画着；载入了而里面全是空气的也算。
    pub fn draws(&self, pos: ChunkPos) -> bool {
        self.live.contains(&pos) || self.world.chunk(pos).is_some_and(|c| c.is_empty())
    }

    /// 编辑世界。改动在下一次 `update` 里转为网格重建。
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

mod budget;
mod cover;
mod depth;
mod diag;
mod finishes;
mod group;
mod jobs;
#[cfg(test)]
mod jobs_tests;
mod light_busy;
mod light_jobs;
mod light_order;
mod light_wait;
mod mesh_jobs;
mod mesh_queue;
mod metrics;
mod motion;
mod report;
mod tickets;
mod tiers;
mod unload;
mod uploads;
mod watch;
