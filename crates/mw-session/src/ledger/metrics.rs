//! Host diagnostics only. No wall clock in operation admission or simulation.
use super::{Inner, LedgerConfig, ReceiptLedger};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

/// Current logical charge and cumulative counters. Sample after a run for exact totals.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReceiptStats {
    /// 当前全服回执计费字节数（共享回复体只计一次）。
    pub bytes: usize,
    /// 当前单玩家最高回执计费字节数。
    pub max_player_bytes: usize,
    /// 累计命中回执重放（`Admit::Replay`）的次数。
    pub hits: u64,
    /// 累计因操作号已退役或淘汰被拒（`Admit::Stale`）的次数。
    pub stale: u64,
    /// 累计淘汰的回执条数。
    pub evictions: u64,
    /// 累计写入账本的回执条数。
    pub inserts: u64,
    /// 累计复用已存在共享回复体的次数。
    pub shares: u64,
    /// 累计获取账本互斥锁的次数。
    pub locks: u64,
    /// 累计加锁发生竞争等待的次数。
    pub contended: u64,
    /// 累计锁竞争等待耗时（纳秒，仅在配置单调时钟时累加）。
    pub wait_ns: u64,
}

#[derive(Default)]
pub(super) struct Metrics {
    clock: Option<fn() -> u64>,
    pub(crate) hits: AtomicU64,
    pub(crate) stale: AtomicU64,
}

impl ReceiptLedger {
    /// Enable timing of contested acquisitions with a monotonic host clock in nanoseconds.
    pub fn with_clock(cfg: LedgerConfig, clock: fn() -> u64) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            inner: Mutex::default(),
            metrics: Metrics {
                clock: Some(clock),
                ..Default::default()
            },
        })
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Inner> {
        let mut guard = match self.inner.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let start = self.metrics.clock.map(|now| now());
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let (Some(now), Some(start)) = (self.metrics.clock, start) {
                    g.wait_ns += now().saturating_sub(start);
                }
                g.contended += 1;
                g
            }
        };
        guard.locks += 1;
        guard
    }

    /// Reading diagnostics does not count as a measured request or acquisition.
    pub fn stats(&self) -> ReceiptStats {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        ReceiptStats {
            bytes: g.budget.total as usize,
            max_player_bytes: g.players.max_bytes(),
            hits: self.metrics.hits.load(Relaxed),
            stale: self.metrics.stale.load(Relaxed),
            evictions: g.budget.evictions,
            inserts: g.budget.inserts,
            shares: g.budget.shared_hits,
            locks: g.locks,
            contended: g.contended,
            wait_ns: g.wait_ns,
        }
    }

    pub(crate) fn record(&self, outcome: &crate::Admit) {
        let counter = match outcome {
            crate::Admit::Replay(_) => &self.metrics.hits,
            crate::Admit::Stale { .. } => &self.metrics.stale,
            _ => return,
        };
        counter.fetch_add(1, Relaxed);
    }
}
