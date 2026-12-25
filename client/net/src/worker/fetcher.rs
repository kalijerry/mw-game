//! 区块下载任务：独立于主循环运行，由近到远、多个同时取，结果交回主循环安装。
//!
//! 主线程每帧把视距内还缺的区块全要一遍。这里去重后只取服务端开放范围内的，每次挑离玩家
//! 最近的一批。高延迟下一问一答太慢，所以一个请求带一批，同时在途几批。
use super::chunks::CooldownKind;
use mw_network::authority::LiveClient;
use mw_network::snapshot::Transfer;
use mw_network::sync::View;
use mw_network::{Mode, RequestError};
use mw_world::{BlockPos, BlockRegistry, ChunkPos, Coord};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

mod pacing;
mod queue;
use pacing::Pacing;
use queue::Queue;
#[cfg(test)]
mod tests;

const LOOP_TICK: Duration = Duration::from_millis(20);

pub(super) enum Ask {
    /// 入场或换落点：从这里起取。序号对得上的位姿才用来移动范围中心。
    Spawn { at: ChunkPos, serial: u64 },
    /// 服务端确认的新视距中心：解除拒绝冷却并解锁已保留的前缘区块。
    ServerCenter(ChunkPos),
    /// 复查一个已装好的区块。
    Refresh(ChunkPos, Box<View>),
    /// 刚改过的区块，插到所有下载前面取整块。
    Urgent(ChunkPos),
    /// 主线程卸载了它，在途的结果也不要了。
    Forget(ChunkPos),
    /// 断线、换维度：清空并暂停，直到下一次 `Spawn`。
    Clear,
    /// 切换到新的客户端实例（例如接入本机弱网转发代理）。
    ReplaceClient(Arc<LiveClient>),
}

pub(super) struct Done {
    pub(super) pos: ChunkPos,
    /// 场景操作号；加载申请就失败时为 0。
    pub(super) op: u64,
    pub(super) result: anyhow::Result<(Transfer, View)>,
}

/// 主循环一侧的句柄。丢弃即停掉任务。
pub(super) struct Fetcher {
    pub(super) ask: mpsc::UnboundedSender<Ask>,
    pub(super) done: mpsc::UnboundedReceiver<Done>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fetcher {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) struct Inputs {
    pub(super) client: Arc<LiveClient>,
    pub(super) mode: Mode,
    pub(super) blocks: Arc<dyn BlockRegistry + Send + Sync>,
    /// 场景操作号，与主循环的阻塞读取共用。
    pub(super) ops: Arc<AtomicU64>,
    /// 只读它记着的开放范围。
    pub(super) source: Arc<crate::RemoteChunkSource>,
    pub(super) wanted: mpsc::UnboundedReceiver<ChunkPos>,
    pub(super) pose: watch::Receiver<(u64, Option<crate::PlayerPose>)>,
    pub(super) flow: Arc<crate::flow::ChunkFlow>,
    pub(super) diag: Arc<crate::ChunkDiag>,
}

impl Fetcher {
    pub(super) fn spawn(inputs: Inputs) -> Self {
        let (ask, asks) = mpsc::unbounded_channel();
        let (done_tx, done) = mpsc::unbounded_channel();
        let task = tokio::spawn(run(inputs, asks, done_tx));
        Self { ask, done, task }
    }
}

/// 失败后多久才再要及分类。申请被拒多半是服务端还没收到新位置，很快再试。
fn backoff(error: &anyhow::Error) -> (Duration, CooldownKind) {
    match RequestError::of(error) {
        Some(RequestError::Busy | RequestError::Timeout) => {
            (Duration::from_millis(250), CooldownKind::Busy)
        }
        Some(RequestError::Rejected | RequestError::StaleDimension) => {
            (Duration::from_secs(1), CooldownKind::Rejected)
        }
        Some(RequestError::TerrainUnreadable) => {
            (Duration::from_secs(30), CooldownKind::Unreadable)
        }
        _ => (Duration::from_secs(5), CooldownKind::Other),
    }
}

struct Job {
    client: Arc<LiveClient>,
    mode: Mode,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    ops: Arc<AtomicU64>,
    /// 带旧视图的是复查。
    wanted: Vec<(ChunkPos, Option<Box<View>>)>,
}

impl Job {
    /// 发出时给每块一个递增的序号，主线程据此丢掉过期的结果。序号 0 表示失败只记在后台。
    async fn run(self) -> Vec<Done> {
        let count = self.wanted.len() as u64;
        let first = self.ops.fetch_add(count, Ordering::Relaxed);
        let asked: Vec<_> = self
            .wanted
            .iter()
            .map(|(p, base)| (*p, base.as_deref()))
            .collect();
        let replies = self
            .client
            .fetch_chunks(self.mode, &asked, self.blocks.as_ref())
            .await;
        let results = match replies {
            Ok(items) => items,
            Err(error) => {
                let code = RequestError::of(&error);
                let again = || match code {
                    Some(code) => code.into(),
                    None => anyhow::anyhow!("{error:#}"),
                };
                return asked
                    .iter()
                    .map(|&(pos, _)| Done {
                        pos,
                        op: 0,
                        result: Err(again()),
                    })
                    .collect();
            }
        };
        asked
            .iter()
            .zip(results)
            .zip(1u64..)
            .map(|((&(pos, base), result), nth)| {
                // 还没载好、或新区块暂时不给：不惊动主线程，过一会儿再要。
                let quiet = result.as_ref().err().is_some_and(|e| {
                    let code = RequestError::of(e);
                    code == Some(RequestError::Busy) || code.is_some() && base.is_none()
                });
                let op = if quiet { 0 } else { first.saturating_add(nth) };
                Done { pos, op, result }
            })
            .collect()
    }
}

async fn run(
    mut inputs: Inputs,
    mut asks: mpsc::UnboundedReceiver<Ask>,
    done: mpsc::UnboundedSender<Done>,
) {
    let mut queue = Queue::default();
    let mut pacing = Pacing::default();
    // 新区块和复查分开，复查的那批不必等别处的地形载入。
    let mut jobs = JoinSet::new();
    let mut refresh = JoinSet::new();
    let mut urgent = JoinSet::new();
    let mut spawn_serial = 0;
    loop {
        // 主线程换了落点后第一次上报位姿起，范围中心跟着玩家走。
        let (serial, pose) = *inputs.pose.borrow();
        if let Some(pose) = pose.filter(|_| serial == spawn_serial) {
            let [x, y, z] = pose.feet.map(|v| v.floor() as Coord);
            queue.center = Some(BlockPos::new(x, y, z).chunk());
        }
        if let Some(view) = inputs.source.open_view() {
            queue.view = view;
        }
        let now = Instant::now();
        while let Ok(pos) = inputs.wanted.try_recv() {
            queue.want(pos, now);
        }
        queue.expire(now);
        let job = |wanted| Job {
            client: inputs.client.clone(),
            mode: inputs.mode,
            blocks: inputs.blocks.clone(),
            ops: inputs.ops.clone(),
            wanted,
        };
        let first = queue.next_urgent();
        if !first.is_empty() {
            inputs.flow.asked(first.len());
            inputs
                .diag
                .mark_batch(&first, mw_optrace::chunks::ChunkStage::Requested);
            urgent.spawn(job(first.into_iter().map(|p| (p, None)).collect()).run());
        }
        while jobs.len() < pacing.max_batches() {
            let batch = queue.next_new();
            if batch.is_empty() {
                break;
            }
            inputs.flow.asked(batch.len());
            inputs
                .diag
                .mark_batch(&batch, mw_optrace::chunks::ChunkStage::Requested);
            jobs.spawn(job(batch.into_iter().map(|p| (p, None)).collect()).run());
        }
        let again = queue.next_refresh();
        if !again.is_empty() {
            let wanted = again.into_iter().map(|(p, v)| (p, Some(v))).collect();
            refresh.spawn(job(wanted).run());
        }
        queue.report(&inputs.flow);
        tokio::select! {
            // 先处理清空，免得旧结果混进新一轮。
            biased;
            ask = asks.recv() => {
                let Some(ask) = ask else { return };
                if let Ask::ReplaceClient(next) = ask {
                    inputs.client = next;
                    continue;
                }
                if let Ask::Spawn { serial, .. } = ask {
                    spawn_serial = serial;
                    inputs.flow.entered();
                }
                pacing.handle(&ask);
                if queue.handle(ask) {
                    jobs = JoinSet::new();
                    refresh = JoinSet::new();
                    urgent = JoinSet::new();
                }
            }
            Some(fin) = jobs.join_next(), if !jobs.is_empty() => {
                let b = fin.unwrap_or_default();
                if !hand_over(&mut queue, b, &done, Some(&inputs.flow), Some(&inputs.diag), Some((&mut pacing, true))) { return; }
            }
            Some(fin) = urgent.join_next(), if !urgent.is_empty() => {
                let b = fin.unwrap_or_default();
                if !hand_over(&mut queue, b, &done, Some(&inputs.flow), Some(&inputs.diag), Some((&mut pacing, false))) { return; }
            }
            Some(fin) = refresh.join_next(), if !refresh.is_empty() => {
                queue.refresh_done();
                if !hand_over(&mut queue, fin.unwrap_or_default(), &done, None, None, None) { return; }
            }
            Some(pos) = inputs.wanted.recv(), if jobs.len() < pacing.max_batches() => {
                queue.want(pos, Instant::now());
            }
            _ = tokio::time::sleep(LOOP_TICK) => {}
        }
    }
}

/// 记账后交给主循环；主循环没了返回假。复查不计数。
fn hand_over(
    queue: &mut Queue,
    batch: Vec<Done>,
    done: &mpsc::UnboundedSender<Done>,
    flow: Option<&crate::flow::ChunkFlow>,
    diag: Option<&crate::ChunkDiag>,
    mut pacing: Option<(&mut Pacing, bool)>,
) -> bool {
    let (now, total, mut busy) = (Instant::now(), batch.len(), 0usize);
    let ok = batch.into_iter().all(|finished| {
        let error = finished.result.as_ref().err();
        if let Some(flow) = flow {
            flow.answered(error.map(RequestError::of));
        }
        if let Some(diag) = diag {
            match error {
                None => diag.mark(finished.pos, mw_optrace::chunks::ChunkStage::Received),
                Some(err) => diag.mark_failed(finished.pos, &format!("{err:#}")),
            }
        }
        let mut failed = error.map(backoff).map(|f| queue.sooner(finished.pos, f));
        if matches!(failed, Some((_, CooldownKind::Busy))) {
            busy += 1;
        }
        if let Some((p, _)) = pacing.as_mut() {
            failed = p.on_result(finished.pos, failed, queue.is_near(finished.pos));
        }
        !queue.finish(finished.pos, failed, now) || done.send(finished).is_ok()
    });
    if let Some((p, true)) = pacing {
        p.observe_batch(total, busy);
    }
    ok
}
