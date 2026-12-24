//! 从 `service` 拆出：`spawn_ticker`、`placements`、`move_reject_counts` 等。

use super::*;

impl AuthorityService {
    /// 启动按固定间隔驱动 [`Self::tick`] 的后台推进任务。
    ///
    /// 推进在阻塞线程池里等待模拟线程，不占用异步工作线程；落后时延后下一次而不是补帧。
    pub fn spawn_ticker(self: &Arc<Self>, interval: Duration) -> tokio::task::JoinHandle<()> {
        let service = Arc::clone(self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                ticker.tick().await;
                let worker = Arc::clone(&service);
                match tokio::task::spawn_blocking(move || worker.tick()).await {
                    Ok(Ok(())) => {}
                    _ => break,
                }
            }
        })
    }

    /// 读取权威地形当前累计的放置次数。
    pub fn placements(&self) -> Result<u64> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Placements(reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 读取累计的移动核对拒绝原因计数（限速 / 碰撞 / 其他）。
    pub fn move_reject_counts(&self) -> super::super::presence::MoveRejectCounts {
        self.move_rejects.snapshot()
    }

    /// 读取当前活跃玩家列表与最新已发布的场景修订号。
    pub fn roster(&self) -> Result<RosterSnapshot> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Roster(reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 读取已授权且仍处于订阅中的最新区块发布句柄，供进程内会话直接共享。
    pub(crate) fn publication(&self, ticket: &[u8; 32], pos: ChunkPos) -> Option<Arc<Publication>> {
        let (player, _) = self.grants.authorize(ticket, pos)?;
        self.grants.subscription(player, pos)?;
        let dim = self.dims.current(player).dim;
        let source = if dim.is_main() {
            Arc::clone(&self.publications)
        } else {
            Arc::clone(&self.extra.get(&dim)?.0)
        };
        let held = source.read().ok()?;
        held.get(&pos).filter(|p| p.pos() == pos).cloned()
    }

    /// 构造共享同一授权表与实时发布缓存的只读场景同步服务。
    pub fn sync_service(self: &Arc<Self>) -> SyncService {
        let grants = self.grants.clone();
        let subscriptions = self.grants.clone();
        let pubs = Arc::clone(&self.publications);
        let extra = Arc::clone(&self.extra);
        let dims = Arc::clone(&self.dims);
        SyncService::with_ledger(
            move |ticket, pos| grants.authorize(ticket, pos),
            move |player, pos| {
                let dim = dims.current(player).dim;
                let source = if dim.is_main() {
                    Arc::clone(&pubs)
                } else {
                    Arc::clone(&extra.get(&dim)?.0)
                };
                let held = source.read().ok()?;
                held.get(&pos).map(|p| (**p).clone())
            },
            Arc::clone(&self.ledger),
        )
        .with_gate(Arc::clone(&self.dims))
        .with_subscription(move |player, pos| subscriptions.subscription(player, pos))
    }
}
