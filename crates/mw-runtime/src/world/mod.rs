//! 世界运行实例：装配系统、调度步进、命令提交、快照只读视图、确定性摘要与持久化。

mod commit;
mod events;
mod exec;
mod group;
mod host;
mod names;
mod packs;
mod steady;

pub use group::{GroupCmd, Part};
pub use steady::{SteadyContext, SteadySpan};

use crate::command::{CommandError, CommandLog, Lookup, RawCmd, Receipt};
use crate::context::{Event, Views};
use crate::module::{BuildError, Builder, PackPlan, SavedPacks, WorldConfig};
use crate::persist::{load_world, save_world, LoadReport, SaveError};
use crate::registry::{Handle, NameTable, Registry};
use crate::schedule::{self, Batch};
use mw_save::StateStore;
use std::collections::BTreeMap;
use std::sync::Arc;
mod submit;

/// 推进一次或一段游戏时间后的统计，仅作性能观察，不得影响游戏规则。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepReport {
    /// 经过的固定步数。
    pub ticks: u32,
    /// 实际被唤醒并执行 `tick` 的系统次数。
    pub systems_run: u32,
    /// 实际执行过系统的批次数。
    pub batches: u32,
    /// 单批最大墙钟耗时，单位纳秒。
    pub max_batch_ns: u64,
}

/// 运行推进期间的致命逻辑错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// 系统请求了不大于当前时刻的唤醒时间，会导致时钟停滞。
    InvalidWake {
        /// 发出非法唤醒的系统名。
        system: &'static str,
        /// 请求的唤醒时刻。
        at: u64,
        /// 当前世界时刻。
        now: u64,
    },
    /// 推进目标超出 `u64` 毫秒上限。
    ClockOverflow,
    /// 分组提交在部分应用后失败，世界已置毒，拒绝继续推进。
    Poisoned(String),
}

/// 持有全部状态、注册表、调度计划与命令账本的唯一权威世界实例。
pub struct World {
    pub(crate) guards: Vec<crate::joint::Guard>,
    pub(crate) joints: Vec<crate::joint::Joint>,
    pub(crate) cfg: WorldConfig,
    pub(crate) now_ms: u64,
    pub(crate) registry: Registry,
    pub(crate) migrations: mw_migrate::Registry,
    pub(crate) batches: Vec<Batch>,
    pub(crate) views: Views,
    pub(crate) incoming: Vec<Event>,
    pub(crate) next_seq: u64,
    pub(crate) dropped_events: u64,
    /// 过期时没有任何系统读过的事件类型。以后有系统读到了就移出。
    pub(crate) unheard: std::collections::BTreeSet<std::any::TypeId>,
    pub(crate) commands: CommandLog,
    pub(crate) poisoned: Option<String>,
    /// 最近一次读档的持久名称表，含本次未装配的条目。保存时只追加不重排。
    pub(crate) persisted_tables: BTreeMap<String, NameTable>,
    pub(crate) kept_domains: BTreeMap<String, (u64, Option<u64>)>,
    pub(crate) pack_plan: Option<PackPlan>,
    pub(crate) saved_packs: SavedPacks,
    /// 各分页系统最后一次写出或读入的页记录。
    pub(crate) page_ledgers: std::sync::Mutex<BTreeMap<&'static str, mw_save::paged::PageLedger>>,
    pub(crate) pool: Option<Arc<rayon::ThreadPool>>,
    #[cfg(feature = "telemetry")]
    pub(crate) telemetry: Option<mw_telemetry::Telemetry>,
}

impl World {
    pub(crate) fn new(
        b: Builder,
        shared_pool: Option<Arc<rayon::ThreadPool>>,
    ) -> Result<Self, BuildError> {
        let registry = b.registry.freeze()?;
        let batches = schedule::compile(b.nodes)?;
        let pool = match (b.cfg.threads > 1, shared_pool) {
            (false, _) => None,
            (true, Some(p)) => Some(p),
            (true, None) => Some(Arc::new(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(b.cfg.threads)
                    .thread_name(|i| format!("mw-sim-{i}"))
                    .build()
                    .map_err(|e| BuildError::Pool(e.to_string()))?,
            )),
        };
        let mut views = Views::new();
        for batch in &batches {
            for node in &batch.nodes {
                views.insert(node.name, (node.revision, node.system.snapshot()));
            }
        }
        Ok(Self {
            cfg: b.cfg,
            joints: Vec::new(),
            guards: Vec::new(),
            now_ms: 0,
            registry,
            migrations: b.migrations,
            batches,
            views,
            incoming: Vec::new(),
            next_seq: 0,
            dropped_events: 0,
            unheard: Default::default(),
            commands: CommandLog::default(),
            poisoned: None,
            persisted_tables: BTreeMap::new(),
            kept_domains: BTreeMap::new(),
            pack_plan: None,
            saved_packs: SavedPacks::default(),
            page_ledgers: Default::default(),
            pool,
            #[cfg(feature = "telemetry")]
            telemetry: None,
        })
    }

    /// 挂接运行时遥测中枢，用于记录调度批次分段耗时。
    #[cfg(feature = "telemetry")]
    pub fn set_telemetry(&mut self, telemetry: mw_telemetry::Telemetry) {
        self.telemetry = Some(telemetry);
    }

    /// 当前整数游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// 配置的固定步长，单位毫秒。
    pub fn tick_ms(&self) -> u32 {
        self.cfg.tick_ms
    }

    /// 当前待运行系统中严格晚于 `now_ms` 的最早唤醒时刻。
    pub fn next_wake_ms(&self) -> Option<u64> {
        self.batches
            .iter()
            .flat_map(|b| &b.nodes)
            .filter_map(|n| n.due)
            .filter(|&d| d > self.now_ms)
            .min()
    }

    /// 冻结后的只读分类注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 查询某个种类的冻结名称表。
    pub fn names(&self, kind: &str) -> Option<&NameTable> {
        self.registry.names(kind)
    }

    /// 将稳定内容标识换算为当前世界的稠密句柄。
    pub fn handle(&self, kind: &str, id: &str) -> Option<Handle> {
        self.registry.handle(kind, id)
    }

    /// 累计因保留一步仍未被任何系统读取而丢弃的事件总数。
    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    /// 查询指定系统当前的快照修订号。
    pub fn revision(&self, system: &str) -> Option<u64> {
        self.views.get(system).map(|(rev, _)| *rev)
    }

    /// 读取首个匹配该快照类型的系统只读视图及其修订号，不会触发快照重建。
    pub fn snapshot<S: Send + Sync + 'static>(&self) -> Option<(u64, &S)> {
        for (rev, value) in self.views.values() {
            if let Some(typed) = value.downcast_ref::<S>() {
                return Some((*rev, typed));
            }
        }
        None
    }

    /// 按系统名称读取指定类型的只读快照及其修订号。
    pub fn snapshot_of<S: Send + Sync + 'static>(&self, system: &str) -> Option<(u64, &S)> {
        let (rev, value) = self.views.get(system)?;
        Some((*rev, value.downcast_ref::<S>()?))
    }
}
