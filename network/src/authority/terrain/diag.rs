//! 服务端区块流水线诊断记录：只读记录排队、生成/读档、发送与失败原因，不改变调度顺序或预算。
//!
//! 默认关闭，关闭时每次检查仅一次宽松原子读。打开后写入固定容量环形缓冲，不随运行时间增长。

use mw_optrace::chunks::ChunkStage;
use mw_world::ChunkPos;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// 服务端区块事件环形缓冲上限。
pub const MAX_EVENTS: usize = 1024;

/// 一条服务端区块流水线事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerChunkEvent {
    /// 区块坐标（64 位 `Coord`）。
    pub pos: ChunkPos,
    /// 进入的状态（`ServerQueued` / `Generating` / `Sending` / `Failed`）。
    pub stage: ChunkStage,
    /// 距记录器启动经过的微秒数。
    pub at_us: u64,
    /// 失败原因；非失败为空。
    pub reason: Option<String>,
}

/// 进程内单个服务端实例共享的固定大小记录器。
pub struct ServerChunkDiag {
    enabled: AtomicBool,
    started: Instant,
    events: Mutex<VecDeque<ServerChunkEvent>>,
}

impl Default for ServerChunkDiag {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerChunkDiag {
    /// 创建默认关闭的服务端区块诊断记录器。
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            started: Instant::now(),
            events: Mutex::new(VecDeque::new()),
        }
    }

    /// 开关记录。关闭后打点仅做一次原子读。
    #[allow(dead_code)]
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    /// 当前是否正在记录。
    #[allow(dead_code)]
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// 记录一个区块状态；关闭时直接返回。
    #[inline]
    pub fn record(&self, pos: ChunkPos, stage: ChunkStage) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.push(pos, stage, None);
    }

    /// 记录一次失败及原因；关闭时直接返回。
    #[inline]
    pub fn record_failed(&self, pos: ChunkPos, reason: &str) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.push(pos, ChunkStage::Failed, Some(reason.to_owned()));
    }

    fn push(&self, pos: ChunkPos, stage: ChunkStage, reason: Option<String>) {
        let at_us = self.started.elapsed().as_micros() as u64;
        let mut guard = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.len() == MAX_EVENTS {
            guard.pop_front();
        }
        guard.push_back(ServerChunkEvent {
            pos,
            stage,
            at_us,
            reason,
        });
    }

    /// 导出当前环形缓冲中的全部事件副本。
    #[allow(dead_code)]
    pub fn snapshot(&self) -> Vec<ServerChunkEvent> {
        let guard = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        guard.iter().cloned().collect()
    }

    /// 清空已记录事件。
    #[allow(dead_code)]
    pub fn clear(&self) {
        let mut guard = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        guard.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_records_nothing_and_enabled_bounds_ring() {
        let diag = ServerChunkDiag::new();
        assert!(!diag.is_enabled());
        diag.record(ChunkPos::new(0, 0, 0), ChunkStage::ServerQueued);
        assert!(diag.snapshot().is_empty());

        diag.set_enabled(true);
        for i in 0..(MAX_EVENTS as i64 + 10) {
            diag.record(ChunkPos::new(i, 0, 0), ChunkStage::Generating);
        }
        let snap = diag.snapshot();
        assert_eq!(snap.len(), MAX_EVENTS);
        assert_eq!(snap.first().unwrap().pos.x, 10);

        diag.record_failed(ChunkPos::new(9, 0, -3), "region corrupt");
        let last = diag.snapshot().pop().unwrap();
        assert_eq!(last.stage, ChunkStage::Failed);
        assert_eq!(last.reason.as_deref(), Some("region corrupt"));
    }
}
