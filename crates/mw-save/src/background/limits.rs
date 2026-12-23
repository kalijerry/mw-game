//! 写盘背压阈值与字节预算统计（覆盖冻结页、待写、在途和编码临时内存）。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 背压阈值，先到为准。
#[derive(Clone, Copy, Debug)]
pub struct SaveLimits {
    /// 软上限：待提交区块数达到它就提前交给写盘线程。
    pub soft_chunks: usize,
    /// 软上限：总预算字节（冻结页 + 待写 + 在途 + 编码临时）达到它就提前交给写盘线程。
    pub soft_bytes: usize,
    /// 硬上限：待提交区块数达到它，主线程要暂停卸载或等落盘。
    pub hard_chunks: usize,
    /// 硬上限：总预算字节达到它，暂停卸载并拒收超限单笔冻结页。
    pub hard_bytes: usize,
}

impl Default for SaveLimits {
    fn default() -> Self {
        Self {
            soft_chunks: 8192,
            soft_bytes: 64 << 20,
            hard_chunks: 16384,
            hard_bytes: 128 << 20,
        }
    }
}

/// 后台保存当前占用的四类字节预算明细。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BudgetBreakdown {
    /// 已冻结但尚未确认的脏页估算字节。
    pub frozen_pages: usize,
    /// 待写的区块、整域、元数据、页目录根及非主维度暂存字节。
    pub pending_writes: usize,
    /// 已提交给写盘线程但尚未收到回执的在途批次字节。
    pub in_flight: usize,
    /// 已冻结/在途的编码临时内存估算与后台编码当前临时字节。
    pub temp_encoding: usize,
    /// 后台编码期间观测到的临时内存峰值字节。
    pub peak_temp_encoding: usize,
}

impl BudgetBreakdown {
    /// 当前四类预算合计（饱和相加）。
    pub fn total(&self) -> usize {
        self.frozen_pages
            .saturating_add(self.pending_writes)
            .saturating_add(self.in_flight)
            .saturating_add(self.temp_encoding)
    }
}

/// 与写盘线程共享的临时编码内存计数器。
#[derive(Clone, Default)]
pub(super) struct TempBudget {
    cur: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
}

impl TempBudget {
    pub(super) fn acquire(&self, bytes: usize) -> TempGuard {
        let now = self.cur.fetch_add(bytes, Ordering::SeqCst) + bytes;
        self.peak.fetch_max(now, Ordering::SeqCst);
        TempGuard {
            budget: self.clone(),
            bytes,
        }
    }

    pub(super) fn current(&self) -> usize {
        self.cur.load(Ordering::SeqCst)
    }

    pub(super) fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
}

pub(super) struct TempGuard {
    budget: TempBudget,
    bytes: usize,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        self.budget.cur.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}
