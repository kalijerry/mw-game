//! 区块收发的计数，给开发者工具查“地形为什么没来”。只记数，不影响收发。

use mw_network::RequestError;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// 某一刻的计数。除 `queued`、`flying`、`cooling` 是当前值外，都从本次进场起累计。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkStats {
    /// 要过多少块新区块（含改过后重取）。
    pub asked: u64,
    /// 收到多少块。
    pub received: u64,
    /// 服务端回“读不出”的次数。
    pub unreadable: u64,
    /// 被拒次数。
    pub rejected: u64,
    /// 服务端忙或超时的次数。
    pub busy: u64,
    /// 其余失败次数。
    pub failed: u64,
    /// 排队还没发的块数。
    pub queued: u64,
    /// 发出去还没回来的块数。
    pub flying: u64,
    /// 失败后在冷却的块数。
    pub cooling: u64,
    /// 进场（认下落点）到现在的秒数；还没进场为 `None`。
    pub since_entry: Option<f64>,
    /// 服务端最近一次说明读不出的原文。
    pub unreadable_reason: Option<String>,
}

#[derive(Default)]
struct Inner {
    stats: ChunkStats,
    entered: Option<Instant>,
}

/// 后台线程写、主线程读的共享计数。
#[derive(Default)]
pub(crate) struct ChunkFlow {
    inner: Mutex<Inner>,
    queued: AtomicU64,
    flying: AtomicU64,
    cooling: AtomicU64,
}

impl ChunkFlow {
    fn with(&self, f: impl FnOnce(&mut Inner)) {
        if let Ok(mut inner) = self.inner.lock() {
            f(&mut inner);
        }
    }

    /// 重新进场：累计数清零，读不出的原文保留。
    pub(crate) fn entered(&self) {
        self.with(|i| {
            let reason = i.stats.unreadable_reason.take();
            i.stats = ChunkStats {
                unreadable_reason: reason,
                ..Default::default()
            };
            i.entered = Some(Instant::now());
        });
    }

    pub(crate) fn asked(&self, n: usize) {
        self.with(|i| i.stats.asked += n as u64);
    }

    /// 一块的结果：`None` 是收到了。
    pub(crate) fn answered(&self, failed: Option<Option<RequestError>>) {
        self.with(|i| {
            let count = match failed {
                None => &mut i.stats.received,
                Some(Some(RequestError::TerrainUnreadable)) => &mut i.stats.unreadable,
                Some(Some(RequestError::Rejected)) => &mut i.stats.rejected,
                Some(Some(RequestError::Busy | RequestError::Timeout)) => &mut i.stats.busy,
                Some(_) => &mut i.stats.failed,
            };
            *count += 1;
        });
    }

    pub(crate) fn pending(&self, queued: usize, flying: usize, cooling: usize) {
        self.queued.store(queued as u64, Relaxed);
        self.flying.store(flying as u64, Relaxed);
        self.cooling.store(cooling as u64, Relaxed);
    }

    /// 是服务端“读不出”的提示就记下原文。
    pub(crate) fn notice(&self, text: &str) {
        if text.starts_with(mw_network::UNREADABLE_NOTICE) {
            self.with(|i| i.stats.unreadable_reason = Some(text.to_owned()));
        }
    }

    pub(crate) fn snapshot(&self) -> ChunkStats {
        let mut stats = ChunkStats::default();
        self.with(|i| {
            stats = i.stats.clone();
            stats.since_entry = i.entered.map(|at| at.elapsed().as_secs_f64());
        });
        stats.queued = self.queued.load(Relaxed);
        stats.flying = self.flying.load(Relaxed);
        stats.cooling = self.cooling.load(Relaxed);
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_split_by_outcome_and_restart_on_entry() {
        let flow = ChunkFlow::default();
        assert_eq!(flow.snapshot().since_entry, None);
        flow.asked(3);
        flow.answered(None);
        flow.answered(Some(Some(RequestError::TerrainUnreadable)));
        flow.notice("无关的聊天");
        flow.notice(&format!("{}（区域 0.0.0）", mw_network::UNREADABLE_NOTICE));
        flow.pending(5, 1, 1);
        let s = flow.snapshot();
        assert_eq!((s.asked, s.received, s.unreadable, s.queued), (3, 1, 1, 5));
        assert!(s.unreadable_reason.unwrap().contains("区域"));
        flow.entered();
        let s = flow.snapshot();
        assert_eq!((s.asked, s.received), (0, 0));
        assert!(s.since_entry.is_some() && s.unreadable_reason.is_some());
    }
}
