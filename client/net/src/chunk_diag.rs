//! 客户端网络侧区块流水线诊断：记录每个区块的请求、收到、失败原因和停留时长。
//!
//! 固定容量（[`MAX_TRACKED`]），默认关闭；关闭时每次打点只有一次宽松原子读。
//! 打开后优先保留玩家身边、失败及在途的记录。导出时读取同一会话里的流量。

mod store;

use mw_optrace::chunks::{ChunkCapture, ChunkStage, ChunkTraffic};
use mw_world::ChunkPos;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;
use store::Inner;

/// 容量不超过原有文件上限，避免编码时再次无序截断。
pub const MAX_TRACKED: usize = mw_optrace::chunks::MAX_RECORDS;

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

// 只持有计数器，不延长会话或连接的寿命。后台握手完成前流量表可能尚未就绪。
struct Counters {
    flow: Arc<crate::flow::ChunkFlow>,
    traffic: Arc<OnceLock<Arc<crate::Traffic>>>,
}

impl Counters {
    fn read(&self) -> ChunkTraffic {
        let stats = self.flow.snapshot();
        let tally = self
            .traffic
            .get()
            .map(|t| t.peek("chunks"))
            .unwrap_or_default();
        ChunkTraffic {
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
        }
    }
}

/// 跨线程共享的客户端区块诊断表。
pub struct ChunkDiag {
    enabled: AtomicBool,
    radii: AtomicU64,
    inner: Mutex<Inner>,
    counters: Option<Counters>,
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
            counters: None,
        }
    }

    /// 把快照绑定到这一局实际使用的两张统计表。
    pub(crate) fn for_session(
        flow: Arc<crate::flow::ChunkFlow>,
        traffic: Arc<OnceLock<Arc<crate::Traffic>>>,
    ) -> Self {
        Self {
            counters: Some(Counters { flow, traffic }),
            ..Self::new()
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

    /// 错误文本可能很长，只有启用诊断时才格式化。
    #[inline]
    pub(crate) fn mark_error(&self, pos: ChunkPos, err: &anyhow::Error) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let reason = format!("{err:#}");
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.record(pos, ChunkStage::Failed, Some(&reason));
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
                // 流送层只是报了坐标，可能被去重，也可能在网络回包后才送达。
                // 只有下载任务实际发出的一批才计为“请求了”。
                Some(ChunkStage::Requested) => continue,
                Some(st) => inner.record(pos, st, None),
                None => inner.remove(pos),
            }
        }
    }

    /// 记录当前中心区块坐标（64 位 `Coord`）。关闭时也记：它只在换区块时更新，
    /// 漏记一次，开启后原地不动就一直停在原点。
    #[inline]
    pub fn set_center(&self, center: ChunkPos) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.set_center(center);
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

    /// 导出指定视距的快照，独立创建的诊断表没有会话流量。
    pub fn snapshot(&self, center: ChunkPos, radius_h: u32, radius_v: u32) -> ChunkCapture {
        self.capture(Some(center), (radius_h, radius_v))
    }

    /// 使用最近记录的中心和实际视距半径导出快照。
    pub fn snapshot_current(&self) -> ChunkCapture {
        self.capture(None, self.radii())
    }

    fn capture(&self, center: Option<ChunkPos>, (radius_h, radius_v): (u32, u32)) -> ChunkCapture {
        let traffic = self
            .counters
            .as_ref()
            .map(Counters::read)
            .unwrap_or_default();
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let center = center.unwrap_or(inner.center);
        let now = Instant::now();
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
            traffic,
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
