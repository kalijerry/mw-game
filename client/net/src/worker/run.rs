//! 工作线程的主循环：收主线程的消息，按各自的间隔轮流同步。
use super::*;
use mw_world::Coord;

pub(crate) struct Channels {
    pub(crate) req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    pub(crate) cmd_rx: tokio_mpsc::UnboundedReceiver<WorkerMsg>,
    pub(crate) event_tx: mpsc::Sender<SessionEvent>,
    pub(crate) vehicle_rx: tokio::sync::watch::Receiver<Option<crate::VehicleAsk>>,
    pub(crate) helm_rx: tokio::sync::watch::Receiver<Option<crate::HelmAsk>>,
    pub(crate) motion_rx: tokio::sync::watch::Receiver<Vec<[Coord; 3]>>,
    pub(crate) pose_rx: tokio::sync::watch::Receiver<(u64, Option<crate::PlayerPose>)>,
    pub(crate) dig_rx: tokio::sync::watch::Receiver<Option<crate::DigMark>>,
    pub(crate) trail_rx: tokio::sync::watch::Receiver<crate::trail::Unconfirmed>,
    /// 本地虚拟时钟模式下同步冲刷未确认路径步子的请求通道。
    pub(crate) flush_rx: Option<crate::session_move::FlushRx>,
    /// 会话建好后由后台线程放进来。
    pub(crate) traffic: Arc<std::sync::OnceLock<Arc<crate::Traffic>>>,
    pub(crate) flow: Arc<crate::flow::ChunkFlow>,
    pub(crate) chunk_diag: Arc<crate::ChunkDiag>,
    pub(crate) inspect: crate::InspectFeed,
    /// 握手收到的服务端模拟距离上限（0 表示尚未收到）。
    pub(crate) sim_cap: Arc<std::sync::atomic::AtomicU8>,
    /// 最近一次入场响应携带的相对速度位模式。
    pub(crate) spawn_vel: Arc<[std::sync::atomic::AtomicU32; 3]>,
    /// 操作追踪记录。
    pub(crate) ops: Arc<mw_optrace::OpLog>,
    /// 可选的弱网模拟控制句柄。
    pub(crate) netsim: Option<mw_network::netsim::Control>,
    /// 当前会话是否已经接入本机弱网模拟转发代理。
    pub(crate) netsim_routed: Arc<std::sync::atomic::AtomicBool>,
}

pub(crate) fn run(
    opened: crate::config::Opened,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    channels: Channels,
) {
    let Channels {
        req_rx,
        mut cmd_rx,
        event_tx,
        pose_rx,
        dig_rx,
        trail_rx,
        flush_rx,
        vehicle_rx,
        helm_rx,
        motion_rx,
        traffic,
        flow,
        chunk_diag,
        inspect,
        sim_cap,
        spawn_vel,
        ops,
        netsim,
        netsim_routed,
    } = channels;
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = event_tx.send(SessionEvent::StateChanged(SessionState::Disconnected {
            reason: "failed to create async runtime".to_owned(),
        }));
        return;
    };
    rt.block_on(async move {
        let mut w = Worker::over(opened, blocks, source, event_tx);
        w.sim_cap = sim_cap;
        w.flow = Arc::clone(&flow);
        w.chunk_diag = Arc::clone(&chunk_diag);
        w.inspect = inspect;
        w.spawn_vel = spawn_vel;
        w.ops = ops;
        w.netsim = netsim;
        w.netsim_routed = netsim_routed;
        w.sync_netsim_initial().await;
        let _ = traffic.set(w.client.session().traffic());
        w.presence.pose = Some(pose_rx.clone());
        w.presence.dig = Some(dig_rx);
        w.start_mover(trail_rx, flush_rx);
        w.fetcher = Some(fetcher::Fetcher::spawn(fetcher::Inputs {
            client: w.client.clone(),
            mode: w.cfg.mode,
            blocks: w.blocks.clone(),
            ops: w.scene_op.clone(),
            source: w.source.clone(),
            wanted: req_rx,
            pose: pose_rx,
            flow,
            diag: chunk_diag,
        }));
        let mut vehicles_watch = w.watch_vehicles(vehicle_rx.clone());
        let mut drops_watch = w.watch_drops();
        let mut guns_watch = w.watch_guns(vehicle_rx.clone());
        let mut helm_watch = w.send_helm(helm_rx.clone());
        let mut motions_watch = w.watch_motions(motion_rx.clone());
        let mut records_watch = w.watch_op_records();
        w.emit(SessionEvent::StateChanged(SessionState::Connecting));
        let (mut first, mut closed) = (None, false);
        let Some(mut swung) = w.swings.rx.take() else {
            return;
        };
        loop {
            while let Some(msg) = first.take().or_else(|| cmd_rx.try_recv().ok()) {
                if matches!(msg, WorkerMsg::Hold(true) | WorkerMsg::Finish) {
                    w.flush_ops().await;
                    w.batch = None;
                }
                if !w.handle_msg(msg) {
                    w.leave_presence().await;
                    return;
                }
            }
            if w.sync_netsim(true).await {
                vehicles_watch = w.watch_vehicles(vehicle_rx.clone());
                drops_watch = w.watch_drops();
                guns_watch = w.watch_guns(vehicle_rx.clone());
                helm_watch = w.send_helm(helm_rx.clone());
                motions_watch = w.watch_motions(motion_rx.clone());
                records_watch = w.watch_op_records();
            }
            // 保留任务句柄直至会话结束或代理切换时被替换并中止旧任务。
            let _ = (
                &vehicles_watch,
                &drops_watch,
                &guns_watch,
                &helm_watch,
                &motions_watch,
                &records_watch,
            );
            if !w.connected {
                w.batch = None;
                if let Some(at) = w.next_retry_at {
                    if Instant::now() >= at {
                        w.try_connect().await;
                    }
                }
            } else {
                // 挖放先走，免得每次都等一个位置上报的往返。还没报过位置时先报，服务端
                // 靠它决定视距中心。
                if !w.presence.joined() {
                    w.poll_presence().await;
                }
                let mut batch = w.batch.take().unwrap_or(Batch {
                    writes: w.queued_cmds.len(),
                    commands: w.queued_srv_cmds.len(),
                    messages: w.pending_chat.len(),
                });
                if w.connected && !w.held {
                    let queued = w.queued_cmds.len();
                    w.send_queued(w.client.session().is_local(), batch.writes)
                        .await;
                    batch.writes -= queued - w.queued_cmds.len();
                }
                if w.connected {
                    w.poll_presence().await;
                }
                if w.connected && !w.held {
                    if batch.writes > 0 && w.head_may_go() {
                        w.batch = Some(batch);
                    } else {
                        w.flush_srv_cmds(batch.commands).await;
                        w.flush_chat(batch.messages).await;
                    }
                }
                w.flush_window_queries().await;
                w.flush_inspect_query().await;
                w.flush_wardrobe().await;
                if w.connected {
                    w.fetch_urgent().await;
                    w.sync_chunks().await;
                }
            }
            w.sync_drops();
            // 队里还有能发的操作时直接回到收件处，不额外等一个轮询间隔。
            if w.connected && !w.held && w.in_flight.is_none() && w.head_may_go() {
                w.finish_polls().await;
                continue;
            }
            // 有命令或有查询回来就马上再走一圈；别的活按固定间隔看一眼。
            tokio::select! {
                msg = cmd_rx.recv(), if !closed => match msg {
                    Some(msg) => first = Some(msg),
                    None => closed = true,
                },
                Some(done) = swung.recv() => w.land_swing(done).await,
                arrival = w.next_landed() => {
                    match arrival {
                        polls::Arrival::Poll(done) => w.land(done).await,
                        polls::Arrival::Chunk(done) => w.install_one(done).await,
                    }
                    w.finish_polls().await;
                }
                _ = tokio::time::sleep(LOOP_TICK) => {}
            }
        }
    });
}
