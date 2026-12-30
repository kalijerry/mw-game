//! 连续世界版本增量日志与断线恢复同步计划计算。
use std::collections::VecDeque;

/// 断线恢复时服务端向客户端下发的同步方案。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumePlan {
    /// 客户端版本已与服务端一致，无需补发。
    UpToDate,
    /// 服务端可按连续增量追平客户端版本。
    Deltas {
        /// 增量起点版本号（客户端当前版本）。
        from: u64,
        /// 增量终点版本号（服务端当前版本）。
        to: u64,
    },
    /// 无法或不宜使用增量，需下发全量快照。
    Full {
        /// 全量快照对应的服务端版本号。
        version: u64,
        /// 选择全量快照的原因。
        reason: FullReason,
    },
}
/// 选择全量快照同步的具体原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullReason {
    /// 客户端版本过于陈旧，已超出保留的连续增量窗口。
    TooOld,
    /// 客户端版本高于服务端当前版本。
    FromFuture,
    /// 累计增量字节数大于快照字节数。
    SnapshotSmaller,
}

/// Only a contiguous suffix is usable. The host retains the corresponding data.
pub(crate) struct VersionLog {
    head: u64,
    cap: usize,
    sizes: VecDeque<u64>,
}

impl VersionLog {
    pub fn new(cap: usize) -> Self {
        Self {
            head: 0,
            cap,
            sizes: VecDeque::new(),
        }
    }
    pub fn record(&mut self, version: u64, bytes: u64) {
        if version <= self.head {
            return;
        }
        if version - self.head != 1 {
            self.sizes.clear();
        }
        self.head = version;
        if self.cap > 0 {
            if self.sizes.len() == self.cap {
                self.sizes.pop_front();
            }
            self.sizes.push_back(bytes);
        }
    }
    pub fn plan(&self, from: u64, snapshot: u64) -> ResumePlan {
        let full = |reason| ResumePlan::Full {
            version: self.head,
            reason,
        };
        if from > self.head {
            return full(FullReason::FromFuture);
        }
        if from == self.head {
            return ResumePlan::UpToDate;
        }
        let count = self.head - from;
        if count > self.sizes.len() as u64 {
            return full(FullReason::TooOld);
        }
        let mut budget = snapshot;
        for bytes in self.sizes.iter().rev().take(count as usize) {
            let Some(left) = budget.checked_sub(*bytes) else {
                return full(FullReason::SnapshotSmaller);
            };
            budget = left;
        }
        ResumePlan::Deltas {
            from,
            to: self.head,
        }
    }
}
