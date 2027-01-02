//! 实时权威服务：在独立模拟线程中托管 `World`，通过通道与异步网络线程交互。

mod batch;
mod config;
pub(in crate::authority) mod extra;
pub(in crate::authority) mod inspect;
mod lifecycle;
pub(super) mod loader;
pub(in crate::authority) mod optrace;
mod requirements;
mod salvage;
pub(super) mod terrain;
use super::clock::Clock;
use super::grants::AuthorityGrants;
use super::packs::PackInfo;
use super::queue::{Queue, REQUEST_CAPACITY};
use super::roster::RosterSnapshot;
use super::state::{build_state, handle_request, SimRequest};
use crate::dimension::DimGate;
use crate::sync::{Publication, SyncService};
use anyhow::{ensure, Context, Result};
pub use config::AuthorityConfig;
use mw_runtime::{PackRequirements, ThreadBudget};
use mw_world::ChunkPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::oneshot;
mod spawn_ticker;

type Ready = (
    ThreadBudget,
    PackInfo,
    Option<Arc<loader::Loader>>,
    BTreeMap<DimensionId, crate::authority::state::DimHandle>,
    Option<Arc<Mutex<super::handoff::JournalMetricsSnapshot>>>,
);

/// 运行实时 `mw_runtime::World` 并接收幂等命令的权威服务端句柄（可安全跨线程共享）。
pub struct AuthorityService {
    pub(super) queue: Arc<Queue>,
    pub(super) instance: [u8; 16],
    pub(super) grants: AuthorityGrants,
    pub(super) dims: Arc<DimGate>,
    loads: Option<terrain::Loads>,
    /// 额外维度的发布缓存与区块加载队列（非区域模式没有加载队列）。
    extra: Arc<extra::ExtraDims>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    budget: ThreadBudget,
    ledger: Arc<mw_session::ReceiptLedger>,
    pub(super) rate_limiter: Mutex<mw_session::PlayerRateLimiter>,
    pub(super) started: Clock,
    /// 模拟线程，[`Self::close`] 时等它结束。
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    packs: PackInfo,
    move_rejects: Arc<super::presence::stats::RejectCounters>,
    op_records: Arc<optrace::OpRecords>,
    inspect_log: Arc<inspect::HistoryLog>,
    journal_metrics: Option<Arc<Mutex<super::handoff::JournalMetricsSnapshot>>>,
    pub(super) web: Option<Arc<crate::web::Shared>>,
    /// 进服回复里带给客户端的远景种子。
    pub(super) land: Option<super::land::FarLand>,
    pub(super) far: super::far_stream::ServerCache,
    /// 开服时为了能打开而放弃了什么，要告诉房主。
    recovery_notes: Vec<String>,
}

impl Drop for AuthorityService {
    fn drop(&mut self) {
        self.queue.close();
    }
}

impl AuthorityService {
    fn start(
        cfg: AuthorityConfig,
        recovery_notes: Vec<String>,
        replay_before: u64,
    ) -> Result<Arc<Self>> {
        ensure!(cfg.initial_revision > 0, "invalid initial revision");
        let mut instance = [0; 16];
        aws_lc_rs::rand::fill(&mut instance)
            .map_err(|_| anyhow::anyhow!("startup id unavailable"))?;
        let web = cfg.web.as_ref().map(crate::web::Shared::open);
        let web = web.transpose().map_err(anyhow::Error::msg)?;
        let thread_web = web.clone();
        let move_rejects = Arc::new(super::presence::stats::RejectCounters::default());
        let thread_rejects = Arc::clone(&move_rejects);
        let op_records = Arc::<optrace::OpRecords>::default();
        let thread_records = Arc::clone(&op_records);
        let inspect_log = Arc::<inspect::HistoryLog>::default();
        let thread_inspect = Arc::clone(&inspect_log);
        let positions = cfg.grants.positions();
        ensure!(!positions.is_empty(), "access list is empty");
        let grants = cfg.grants.clone();
        let dir = cfg.save_dir.clone();
        let land = grants
            .shares_seed()
            .then(|| super::land::read(&dir))
            .flatten();
        let rate_limits = cfg.rate_limits;
        let far = super::far_stream::ServerCache::new(cfg.far_limits);
        let ledger = mw_session::ReceiptLedger::new(cfg.receipts);
        let thread_ledger = Arc::clone(&ledger);
        let dims = Arc::new(DimGate::default());
        let extra = extra::ExtraDims::new(grants.regional());
        let thread_extra = Arc::clone(&extra);
        let thread_dims = Arc::clone(&dims);
        let publications = Arc::new(RwLock::new(BTreeMap::new()));
        let pubs_for_thread = Arc::clone(&publications);
        let queue = Arc::new(Queue::new(REQUEST_CAPACITY));
        let worker_queue = Arc::clone(&queue);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<Ready>>();
        let started = Clock::default();
        let thread_clock = started.clone();
        let thread = std::thread::Builder::new()
            .name("mw-authority".into())
            .spawn(move || {
                let worker_queue = super::queue::Attended(worker_queue);
                let mut st = match build_state(
                    cfg,
                    positions,
                    pubs_for_thread,
                    thread_ledger,
                    thread_dims,
                    (thread_clock, replay_before),
                ) {
                    Ok((mut st, budget, packs, handles)) => {
                        let jm = st.storage.handoff.as_ref().map(|h| h.metrics_handle());
                        let _ = ready_tx.send(Ok((budget, packs, st.main_loader(), handles, jm)));
                        super::web_step::attach(&mut st, thread_web);
                        st.presence.2 = thread_rejects;
                        st.debug.op_records = thread_records;
                        st.debug.inspect_log = thread_inspect;
                        if let Some(maker) = &mut st.route.maker {
                            maker.publish = Some((thread_extra, budget));
                        }
                        st
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                while let Some(req) = worker_queue.0.next() {
                    if !worker_queue.0.behind() {
                        st.heard_everyone();
                    }
                    handle_request(&mut st, req);
                }
                super::boundary_bg::finish(&mut st);
            })?;
        let (budget, packs, main, handles, journal_metrics) =
            ready_rx.recv().context("authority thread stopped")??;
        super::players_io::adopt_player_db(&dir)?;
        let loads = main.map(|loader| terrain::Loads::with_loader(loader, budget));
        for (id, handle) in handles {
            extra.insert(id, handle, budget);
        }
        Ok(Arc::new(Self {
            loads,
            extra,
            queue,
            instance,
            grants,
            dims,
            publications,
            budget,
            ledger,
            rate_limiter: Mutex::new(mw_session::PlayerRateLimiter::new(rate_limits)),
            started,
            thread: Mutex::new(Some(thread)),
            packs,
            move_rejects,
            op_records,
            inspect_log,
            journal_metrics,
            web,
            land,
            far,
            recovery_notes,
        }))
    }

    fn control(&self, request: SimRequest) -> Result<()> {
        ensure!(self.queue.control(request), "authority stopped");
        Ok(())
    }

    /// 维度门禁：存档声明的维度、各玩家当前维度与 `dim_epoch`。
    ///
    /// 玩法接线在玩家换维度时调用 [`DimGate::switch`]，在额外维度拥有模拟实例后调用
    /// [`DimGate::mount`]。未挂载的维度会拒绝全部读写，请求不会落到主维度上。
    pub fn dimensions(&self) -> &Arc<DimGate> {
        &self.dims
    }

    /// 本次权威服务实际生效的线程预算。
    pub fn thread_budget(&self) -> ThreadBudget {
        self.budget
    }

    /// 从当前生效装配计划导出的权威必需玩法包清单与摘要。
    pub fn requirements(&self) -> &PackRequirements {
        &self.packs.requirements
    }

    /// 升序列出只保留版本和数据、没有装配到本服的玩法包。
    pub fn dormant_packs(&self) -> &[String] {
        &self.packs.dormant
    }

    /// 返回当前交接日志运行态、自动回收与开服重放指标快照。
    pub fn journal_metrics(&self) -> super::handoff::JournalMetricsSnapshot {
        self.journal_metrics
            .as_ref()
            .and_then(|m| m.lock().ok().map(|g| *g))
            .unwrap_or_default()
    }

    /// 推进一次权威 `World` 固定步，并在快照修订变化时刷新增量发布缓存。
    pub fn tick(&self) -> Result<()> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Tick(reply))?;
        rx.recv().context("authority stopped")?
    }
}
