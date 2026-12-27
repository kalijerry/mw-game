//! 启动后台会话线程：对面可以是远端服务端，也可以是本进程里的权威服务。
use super::*;

impl NetSession {
    /// 创建远程区块源并启动后台联机线程，立即开始加密握手。
    pub fn connect(cfg: RemoteConfig, blocks: Arc<dyn BlockRegistry + Send + Sync>) -> Self {
        let (source, req_rx) = RemoteChunkSource::pair();
        Self::connect_with_source(cfg, blocks, source, req_rx)
    }

    /// 使用外部预创建的 [`RemoteChunkSource`] 启动后台联机线程（便于先构造 `VoxelGame::open_remote`）。
    pub fn connect_with_source(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        Self::start(cfg.open(), blocks, source, req_rx, None, false)
    }

    /// 使用外部预创建的 [`RemoteChunkSource`] 与可选的弱网模拟控制句柄启动后台联机线程。
    pub fn connect_with_source_and_netsim(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
        netsim: Option<netsim::Control>,
    ) -> Self {
        Self::start(cfg.open(), blocks, source, req_rx, netsim, false)
    }

    /// 连本进程里的权威服务，其余与 [`Self::connect_with_source`] 完全一样。
    pub fn connect_local(
        cfg: LocalConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        Self::start(cfg.open(), blocks, source, req_rx, None, true)
    }

    fn start(
        opened: config::Opened,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
        netsim: Option<netsim::Control>,
        local: bool,
    ) -> Self {
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::channel();
        let src = Arc::clone(&source);
        let (pose, pose_rx) = tokio::sync::watch::channel((0, None));
        let (dig, dig_rx) = tokio::sync::watch::channel(None);
        let (walk, trail_rx, flush_rx) = session_move::Walk::new(local);
        let (vehicles, vehicle_rx) = tokio::sync::watch::channel(None);
        let (helm, helm_rx) = tokio::sync::watch::channel(None);
        let (motions, motion_rx) = tokio::sync::watch::channel(Vec::new());
        let traffic = Arc::<OnceLock<_>>::default();
        let shared = Arc::clone(&traffic);
        let flow = Arc::<crate::flow::ChunkFlow>::default();
        let worker_flow = Arc::clone(&flow);
        let chunk_diag = Arc::new(ChunkDiag::for_session(flow.clone(), traffic.clone()));
        let worker_diag = Arc::clone(&chunk_diag);
        let inspect = InspectFeed::new();
        let worker_inspect = inspect.clone();
        let sim_cap = Arc::new(AtomicU8::new(0));
        let worker_sim_cap = Arc::clone(&sim_cap);
        let spawn_vel = Arc::new([const { std::sync::atomic::AtomicU32::new(0) }; 3]);
        let worker_spawn_vel = Arc::clone(&spawn_vel);
        let ops = Arc::<mw_optrace::OpLog>::default();
        let worker_ops = Arc::clone(&ops);
        let netsim_routed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_netsim_routed = Arc::clone(&netsim_routed);
        let worker = std::thread::Builder::new()
            .name("mw-net".into())
            .spawn(move || {
                worker::run(
                    opened,
                    blocks,
                    src,
                    worker::Channels {
                        req_rx,
                        cmd_rx,
                        event_tx,
                        pose_rx,
                        dig_rx,
                        trail_rx,
                        flush_rx,
                        vehicle_rx,
                        helm_rx,
                        motion_rx,
                        traffic: shared,
                        flow: worker_flow,
                        chunk_diag: worker_diag,
                        inspect: worker_inspect,
                        sim_cap: worker_sim_cap,
                        spawn_vel: worker_spawn_vel,
                        ops: worker_ops,
                        netsim,
                        netsim_routed: worker_netsim_routed,
                    },
                )
            })
            .ok();
        Self {
            source,
            pose,
            dig,
            walk,
            vehicles,
            helm,
            motions,
            spawn_serial: AtomicU64::new(0),
            chunk_update_seq: AtomicU64::new(0),
            cmd_tx,
            event_rx: Mutex::new(event_rx),
            actors: actors::ActorFeed::default(),
            worker,
            prediction: AtomicU64::new(0),
            ops,
            traffic,
            flow,
            chunk_diag,
            inspect,
            sim_cap,
            spawn_vel,
            netsim_routed,
        }
    }
}
