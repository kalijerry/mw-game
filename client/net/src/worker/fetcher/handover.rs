//! 区块下载结果向主循环的交接与诊断状态更新。

use super::pacing::Pacing;
use super::queue::Queue;
use super::{backoff, Done};
use crate::worker::chunks::CooldownKind;
use mw_network::RequestError;
use mw_world::ChunkPos;
use std::time::Instant;
use tokio::sync::mpsc;

fn record_diag(
    diag: &crate::ChunkDiag,
    queue: &Queue,
    pos: ChunkPos,
    error: Option<&anyhow::Error>,
    keep: bool,
) {
    // 关闭时不再为诊断解读错误、检查视距或格式化原因。
    if !diag.is_enabled() {
        return;
    }
    if !keep {
        diag.remove(pos);
        return;
    }
    match error {
        None => diag.mark(pos, mw_optrace::chunks::ChunkStage::Received),
        Some(err) => match RequestError::of(err) {
            Some(RequestError::StaleDimension) => diag.remove(pos),
            Some(RequestError::Busy | RequestError::Timeout | RequestError::Rejected) => {
                if !queue.in_any_reach(pos) {
                    diag.remove(pos);
                }
            }
            _ => diag.mark_error(pos, err),
        },
    }
}

/// 记账后交给主循环；主循环没了返回假。复查不计数。
pub(super) fn hand_over(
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
        let mut failed = error.map(backoff).map(|f| queue.sooner(finished.pos, f));
        if matches!(failed, Some((_, CooldownKind::Busy))) {
            busy += 1;
        }
        if let Some((p, _)) = pacing.as_mut() {
            failed = p.on_result(finished.pos, failed, queue.is_near(finished.pos));
        }
        let keep = queue.finish(finished.pos, failed, now);
        if let Some(diag) = diag {
            record_diag(diag, queue, finished.pos, error, keep);
        }
        !keep || done.send(finished).is_ok()
    });
    if let Some((p, true)) = pacing {
        p.observe_batch(total, busy);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::super::Ask;
    use super::*;
    use mw_optrace::chunks::ChunkStage;

    #[test]
    fn hand_over_filters_transient_errors_and_keeps_unreadable_failed() {
        let diag = crate::ChunkDiag::new();
        diag.set_enabled(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut q = Queue::default();
        q.view = [8, 4];
        q.handle(Ask::Spawn {
            at: ChunkPos::new(0, 0, 0),
            serial: 1,
        });
        let (rej, busy, stale, bad, forgot) = (
            ChunkPos::new(1, 0, 0),
            ChunkPos::new(2, 0, 0),
            ChunkPos::new(3, 0, 0),
            ChunkPos::new(4, 0, 0),
            ChunkPos::new(5, 0, 0),
        );
        for p in [rej, busy, stale, bad, forgot] {
            q.want(p, Instant::now());
            diag.mark(p, ChunkStage::Requested);
        }
        let _ = q.next_new();
        q.handle(Ask::Forget(vec![forgot]));
        let batch = vec![
            Done {
                pos: rej,
                op: 1,
                result: Err(RequestError::Rejected.into()),
            },
            Done {
                pos: busy,
                op: 2,
                result: Err(RequestError::Busy.into()),
            },
            Done {
                pos: stale,
                op: 3,
                result: Err(RequestError::StaleDimension.into()),
            },
            Done {
                pos: bad,
                op: 4,
                result: Err(RequestError::TerrainUnreadable.into()),
            },
            Done {
                pos: forgot,
                op: 5,
                result: Err(RequestError::TerrainUnreadable.into()),
            },
        ];
        assert!(hand_over(&mut q, batch, &tx, None, Some(&diag), None));
        let cap = diag.snapshot_current();
        assert_eq!(cap.record_at([1, 0, 0]).stage, ChunkStage::Requested);
        assert_eq!(cap.record_at([2, 0, 0]).stage, ChunkStage::Requested);
        assert_eq!(cap.record_at([3, 0, 0]).stage, ChunkStage::Unrequested);
        assert_eq!(cap.record_at([4, 0, 0]).stage, ChunkStage::Failed);
        assert_eq!(cap.record_at([5, 0, 0]).stage, ChunkStage::Unrequested);
    }
}
