//! 客户端网络侧区块流水线诊断：记录每个区块的请求、收到、失败原因和停留时长。
//!
//! 固定容量（[`MAX_TRACKED`]），默认关闭；关闭时每次打点只有一次宽松原子读。
//! 打开后热路径不分配字符串，仅在失败时保留原因文本；淘汰采用三桶惰性队列均摊 `O(1)`。

mod store;

use mw_optrace::chunks::{ChunkCapture, ChunkStage, ChunkTraffic};
use mw_world::ChunkPos;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use store::Inner;

/// 最多同时追踪多少个区块（足够覆盖视距拉满的一圈及在途区块）。
pub const MAX_TRACKED: usize = 4096;

const DEFAULT_RADIUS_H: u32 = 8;
const DEFAULT_RADIUS_V: u32 = 2;

#[inline]
const fn pack_radii(radius_h: u32, radius_v: u32) -> u64 {
    ((radius_h as u64) << 32) | (radius_v as u64)
}

#[inline]
const fn unpack_radii(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, packed as u32)
}

/// 跨线程共享的客户端区块诊断表。
pub struct ChunkDiag {
    enabled: AtomicBool,
    radii: AtomicU64,
    inner: Mutex<Inner>,
}

impl Default for ChunkDiag {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkDiag {
    /// 创建默认关闭的记录表。
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            radii: AtomicU64::new(pack_radii(DEFAULT_RADIUS_H, DEFAULT_RADIUS_V)),
            inner: Mutex::new(Inner::default()),
        }
    }

    /// 开关记录。关闭时清空已占内存，之后打点仅一次宽松原子读。
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if !on {
            self.clear();
        }
    }

    /// 当前是否开启记录。
    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// 更新当前实际视距半径（水平、垂直，单位：区块），无锁原子写入。
    #[inline]
    pub fn set_radii(&self, radius_h: u32, radius_v: u32) {
        self.radii
            .store(pack_radii(radius_h, radius_v), Ordering::Relaxed);
    }

    /// 读取最近同步的视距半径 `(radius_h, radius_v)`。
    #[inline]
    pub fn radii(&self) -> (u32, u32) {
        unpack_radii(self.radii.load(Ordering::Relaxed))
    }

    /// 记一个状态切换；关闭时立即返回。
    #[inline]
    pub fn mark(&self, pos: ChunkPos, stage: ChunkStage) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.record(pos, stage, None);
    }

    /// 批量记同一状态（减少锁竞争）；关闭时立即返回。
    #[inline]
    pub fn mark_batch(&self, positions: &[ChunkPos], stage: ChunkStage) {
        if positions.is_empty() || !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        for &pos in positions {
            inner.record(pos, stage, None);
        }
    }

    /// 记一次装不上/请求失败及原因；关闭时立即返回。
    #[inline]
    pub fn mark_failed(&self, pos: ChunkPos, reason: &str) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.record(pos, ChunkStage::Failed, Some(reason));
    }

    /// 移除单个已卸载、撤销或越界丢弃的区块记录；关闭时立即返回。
    #[inline]
    pub fn remove(&self, pos: ChunkPos) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.remove(pos);
    }

    /// 批量移除多个区块记录；关闭时立即返回。
    #[inline]
    pub fn remove_batch(&self, positions: &[ChunkPos]) {
        if positions.is_empty() || !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        for &pos in positions {
            inner.remove(pos);
        }
    }

    /// 单次加锁批量应用客户端流式阶段迁移（`None` 表示移除）。
    #[inline]
    pub fn apply_updates(&self, updates: &[(ChunkPos, Option<ChunkStage>)]) {
        if updates.is_empty() || !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        for &(pos, stage) in updates {
            match stage {
                Some(st) => inner.record(pos, st, None),
                None => inner.remove(pos),
            }
        }
    }

    /// 记录当前中心区块坐标（64 位 `Coord`）。
    #[inline]
    pub fn set_center(&self, center: ChunkPos) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.center = center;
    }

    /// 获取最近记录的中心区块坐标。
    pub fn center(&self) -> ChunkPos {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.center
    }

    /// 清空全部记录。
    pub fn clear(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.clear();
    }

    /// 导出以 `center` 为中心的区块诊断快照，合并 `ChunkFlow` 与 `Traffic` 计数。
    pub(crate) fn snapshot_with(
        &self,
        center: ChunkPos,
        radius_h: u32,
        radius_v: u32,
        flow: &crate::flow::ChunkFlow,
        traffic: Option<&crate::Traffic>,
    ) -> ChunkCapture {
        let now = Instant::now();
        let stats = flow.snapshot();
        let tally = traffic.map(|t| t.peek("chunks")).unwrap_or_default();
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let chunks = inner
            .entries
            .iter()
            .map(|(&pos, e)| e.to_record(pos, now))
            .collect();
        ChunkCapture {
            center: [center.x, center.y, center.z],
            radius_h,
            radius_v,
            layer_y: center.y,
            start_unix_ms: inner.start_unix_ms,
            span_us: now.saturating_duration_since(inner.started).as_micros() as u64,
            traffic: ChunkTraffic {
                asked: stats.asked,
                received: stats.received,
                unreadable: stats.unreadable,
                rejected: stats.rejected,
                busy: stats.busy,
                failed: stats.failed,
                queued: stats.queued,
                flying: stats.flying,
                cooling: stats.cooling,
                bytes_received: tally.received,
                slowest_us: tally.slowest.as_micros() as u64,
            },
            chunks,
        }
    }

    /// 导出无流量附加信息的快照（便于单元测试和离线检查）。
    pub fn snapshot(&self, center: ChunkPos, radius_h: u32, radius_v: u32) -> ChunkCapture {
        let flow = crate::flow::ChunkFlow::default();
        self.snapshot_with(center, radius_h, radius_v, &flow, None)
    }

    /// 使用最近记录的中心和实际视距半径导出快照。
    pub fn snapshot_current(&self) -> ChunkCapture {
        let (radius_h, radius_v) = self.radii();
        let flow = crate::flow::ChunkFlow::default();
        let now = Instant::now();
        let stats = flow.snapshot();
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let center = inner.center;
        let chunks = inner
            .entries
            .iter()
            .map(|(&pos, e)| e.to_record(pos, now))
            .collect();
        ChunkCapture {
            center: [center.x, center.y, center.z],
            radius_h,
            radius_v,
            layer_y: center.y,
            start_unix_ms: inner.start_unix_ms,
            span_us: now.saturating_duration_since(inner.started).as_micros() as u64,
            traffic: ChunkTraffic {
                asked: stats.asked,
                received: stats.received,
                unreadable: stats.unreadable,
                rejected: stats.rejected,
                busy: stats.busy,
                failed: stats.failed,
                queued: stats.queued,
                flying: stats.flying,
                cooling: stats.cooling,
                bytes_received: 0,
                slowest_us: 0,
            },
            chunks,
        }
    }

    /// 仅扫描待处理集合导出超时或失败的区块，稳态无待处理项时零分配返回。
    pub fn problem_snapshot(&self, stall_threshold_us: u64) -> ChunkCapture {
        let (radius_h, radius_v) = self.radii();
        let now = Instant::now();
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let center = inner.center;
        let mut chunks = Vec::new();
        for &pos in &inner.pending {
            let Some(e) = inner.entries.get(&pos) else {
                continue;
            };
            let stuck_us = now.saturating_duration_since(e.entered_at).as_micros() as u64;
            let bad = e.stage == ChunkStage::Failed
                || (e.stage.is_waiting() && stuck_us >= stall_threshold_us);
            if bad {
                chunks.push(e.to_record(pos, now));
            }
        }
        ChunkCapture {
            center: [center.x, center.y, center.z],
            radius_h,
            radius_v,
            layer_y: center.y,
            start_unix_ms: inner.start_unix_ms,
            span_us: now.saturating_duration_since(inner.started).as_micros() as u64,
            traffic: ChunkTraffic::default(),
            chunks,
        }
    }
}

#[cfg(test)]
mod tests;
