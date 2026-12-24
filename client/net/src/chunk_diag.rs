//! 客户端网络侧区块流水线诊断：记录每个区块的请求、收到、失败原因和停留时长。
//!
//! 固定容量（[`MAX_TRACKED`]），默认关闭；关闭时每次打点只有一次宽松原子读。
//! 打开后热路径不分配字符串，仅在失败时保留原因文本。

use mw_optrace::chunks::{ChunkCapture, ChunkRecord, ChunkStage, ChunkTraffic};
use mw_world::ChunkPos;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// 最多同时追踪多少个区块（足够覆盖视距拉满的一圈及在途区块）。
pub const MAX_TRACKED: usize = 4096;
/// 每个阶段在结构体里保存耗时。
const STAGES: usize = ChunkStage::ALL.len();

#[derive(Clone, Debug)]
struct Entry {
    stage: ChunkStage,
    first_at: Instant,
    entered_at: Instant,
    steps_us: [Option<u64>; STAGES],
    reason: Option<Box<str>>,
    seq: u64,
}

impl Entry {
    fn new(stage: ChunkStage, now: Instant, seq: u64, reason: Option<&str>) -> Self {
        Self {
            stage,
            first_at: now,
            entered_at: now,
            steps_us: [None; STAGES],
            reason: reason.map(Box::from),
            seq,
        }
    }

    fn transition(&mut self, stage: ChunkStage, now: Instant, seq: u64, reason: Option<&str>) {
        if self.stage != stage {
            let spent = now.saturating_duration_since(self.entered_at).as_micros() as u64;
            let slot = &mut self.steps_us[self.stage.index()];
            *slot = Some(slot.unwrap_or(0).saturating_add(spent));
            self.stage = stage;
            self.entered_at = now;
        }
        self.seq = seq;
        if let Some(why) = reason {
            self.reason = Some(Box::from(why));
        } else if stage == ChunkStage::Received || stage == ChunkStage::Shown {
            self.reason = None;
        }
    }
}

struct Inner {
    started: Instant,
    start_unix_ms: u64,
    next_seq: u64,
    center: ChunkPos,
    entries: HashMap<ChunkPos, Entry>,
}

impl Default for Inner {
    fn default() -> Self {
        let start_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        Self {
            started: Instant::now(),
            start_unix_ms,
            next_seq: 0,
            center: ChunkPos::new(0, 0, 0),
            entries: HashMap::new(),
        }
    }
}

impl Inner {
    fn evict_oldest_if_full(&mut self) {
        if self.entries.len() < MAX_TRACKED {
            return;
        }
        // 优先淘汰已完成或最早未更新的非失败条目，避免丢掉当前装不上的线索。
        let victim = self
            .entries
            .iter()
            .min_by_key(|(_, e)| (e.stage == ChunkStage::Failed, e.seq))
            .map(|(&pos, _)| pos);
        if let Some(pos) = victim {
            self.entries.remove(&pos);
        }
    }

    fn record(&mut self, pos: ChunkPos, stage: ChunkStage, reason: Option<&str>) {
        let now = Instant::now();
        self.next_seq = self.next_seq.wrapping_add(1);
        let seq = self.next_seq;
        if let Some(entry) = self.entries.get_mut(&pos) {
            entry.transition(stage, now, seq, reason);
            return;
        }
        self.evict_oldest_if_full();
        self.entries
            .insert(pos, Entry::new(stage, now, seq, reason));
    }
}

/// 跨线程共享的客户端区块诊断表。
#[derive(Default)]
pub struct ChunkDiag {
    enabled: AtomicBool,
    inner: Mutex<Inner>,
}

impl ChunkDiag {
    /// 创建默认关闭的记录表。
    pub fn new() -> Self {
        Self::default()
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
        inner.entries.clear();
        inner.next_seq = 0;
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
            .map(|(&pos, e)| {
                let stuck_us = now.saturating_duration_since(e.entered_at).as_micros() as u64;
                let total_us = now.saturating_duration_since(e.first_at).as_micros() as u64;
                let mut steps_us = e.steps_us;
                steps_us[e.stage.index()] = Some(
                    steps_us[e.stage.index()]
                        .unwrap_or(0)
                        .saturating_add(stuck_us),
                );
                ChunkRecord {
                    pos: [pos.x, pos.y, pos.z],
                    stage: e.stage,
                    stuck_us,
                    total_us,
                    steps_us,
                    reason: e.reason.as_deref().unwrap_or_default().to_owned(),
                }
            })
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
}

#[cfg(test)]
mod tests;
