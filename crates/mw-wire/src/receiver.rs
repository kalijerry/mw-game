//! 区块与实体增量修订链的接收端缓冲、去重、乱序重排与窗口收尾。

use crate::{ChunkDelta, ChunkFull, EntityDelta};
use mw_world::ChunkPos;
use std::collections::BTreeMap;
/// 接收区块快照或增量后的处理结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// 已按序接受并推进修订号，可从 [`Receiver::take_ready`] 取出就绪增量。
    Applied,
    /// 修订号不高于当前已接收版本，已忽略。
    Duplicate,
    /// 前驱增量尚未到达，已暂存等待补齐。
    Buffered,
    /// 出现无法衔接的修订缺口或缓冲超限，需重新请求该区块全量快照。
    NeedFull(ChunkPos),
}
/// 接收实体快照或增量后的处理结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityApplied {
    /// 已按序接受并推进修订号。
    Applied,
    /// 修订号不高于当前已接收版本，已忽略。
    Duplicate,
    /// 前驱增量尚未到达，已暂存等待补齐。
    Buffered,
    /// 出现无法衔接的修订缺口或缓冲超限，需重新请求全量快照。
    NeedFull,
}

struct Chain<D> {
    rev: Option<u64>,
    pending: BTreeMap<u64, (u64, D)>,
}
impl<D> Default for Chain<D> {
    fn default() -> Self {
        Self {
            rev: None,
            pending: BTreeMap::new(),
        }
    }
}
impl<D> Chain<D> {
    fn drain(&mut self, ready: &mut Vec<D>) {
        let mut rev = self.rev.unwrap_or(0);
        while let Some((end, d)) = self.pending.remove(&rev) {
            ready.push(d);
            rev = end;
            self.rev = Some(rev);
        }
        while self
            .pending
            .first_key_value()
            .is_some_and(|(&base, _)| base < rev)
        {
            self.pending.pop_first();
        }
    }
    fn full(&mut self, rev: u64, ready: &mut Vec<D>) -> EntityApplied {
        if self.rev.is_some_and(|v| v >= rev) {
            return EntityApplied::Duplicate;
        }
        self.rev = Some(rev);
        self.drain(ready);
        EntityApplied::Applied
    }
    fn append(
        &mut self,
        base: u64,
        new: u64,
        d: D,
        cap: usize,
        ready: &mut Vec<D>,
    ) -> EntityApplied {
        let at = self.rev.unwrap_or(0);
        if new <= at {
            return EntityApplied::Duplicate;
        }
        if base < at || new <= base {
            self.pending.clear();
            return EntityApplied::NeedFull;
        }
        if base == at {
            self.rev = Some(new);
            ready.push(d);
            self.drain(ready);
            return EntityApplied::Applied;
        }
        if self.pending.get(&base).is_none_or(|(end, _)| new > *end) {
            self.pending.insert(base, (new, d));
        }
        if self.pending.len() > cap {
            self.pending.clear();
            EntityApplied::NeedFull
        } else {
            EntityApplied::Buffered
        }
    }
}

/// 按区块维护修订链与待应用增量缓冲的接收端状态机。
pub struct Receiver {
    max_pending: usize,
    chunks: BTreeMap<ChunkPos, Chain<ChunkDelta>>,
    ready: Vec<ChunkDelta>,
}
impl Default for Receiver {
    fn default() -> Self {
        Self::new(16)
    }
}
impl Receiver {
    /// 创建接收端，限制每个区块最多缓冲 `max_pending` 条乱序增量。
    pub fn new(max_pending: usize) -> Self {
        Self {
            max_pending,
            chunks: BTreeMap::new(),
            ready: Vec::new(),
        }
    }
    /// The host installs the snapshot only when accepted, before draining ready deltas.
    pub fn on_full(&mut self, f: ChunkFull) -> Applied {
        let chain = self.chunks.entry(f.pos).or_default();
        if chain.rev.is_some_and(|r| r >= f.rev) {
            return Applied::Duplicate;
        }
        self.ready.retain(|d| d.pos != f.pos);
        chain.full(f.rev, &mut self.ready);
        Applied::Applied
    }
    /// 尝试按修订链追加区块增量，返回接受、去重、缓冲或重传请求状态。
    pub fn on_delta(&mut self, d: ChunkDelta) -> Applied {
        let pos = d.pos;
        let chain = self.chunks.entry(pos).or_default();
        match chain.append(d.base_rev, d.new_rev, d, self.max_pending, &mut self.ready) {
            EntityApplied::Applied => Applied::Applied,
            EntityApplied::Duplicate => Applied::Duplicate,
            EntityApplied::Buffered => Applied::Buffered,
            EntityApplied::NeedFull => Applied::NeedFull(pos),
        }
    }
    /// 区块被卸载后调用：丢掉它的修订链和尚未取走的增量。之后再收到该区块要先收整帧。
    pub fn forget(&mut self, pos: ChunkPos) {
        self.chunks.remove(&pos);
        self.ready.retain(|d| d.pos != pos);
    }
    /// 正在跟踪修订链的区块数，供宿主核对淘汰是否生效。
    pub fn tracked_chunks(&self) -> usize {
        self.chunks.len()
    }
    /// 取出并清空当前已连续就绪的区块增量列表。
    pub fn take_ready(&mut self) -> Vec<ChunkDelta> {
        std::mem::take(&mut self.ready)
    }
    /// 查询指定区块当前已接受的最新修订号。
    pub fn revision(&self, pos: ChunkPos) -> Option<u64> {
        self.chunks.get(&pos)?.rev
    }
    /// End a bounded receive window if missing predecessors have not arrived.
    pub fn finish_window(&mut self) -> Vec<ChunkPos> {
        self.chunks
            .iter_mut()
            .filter_map(|(&pos, c)| {
                if c.pending.is_empty() {
                    return None;
                }
                c.pending.clear();
                Some(pos)
            })
            .collect()
    }
}

/// One receiver per entity domain. Version 0 starts with an empty entity set.
pub struct EntityReceiver {
    max_pending: usize,
    chain: Chain<EntityDelta>,
    ready: Vec<EntityDelta>,
}
impl Default for EntityReceiver {
    fn default() -> Self {
        Self::new(16)
    }
}
impl EntityReceiver {
    /// 创建实体接收端，限制最多缓冲 `max_pending` 条乱序增量。
    pub fn new(max_pending: usize) -> Self {
        Self {
            max_pending,
            chain: Chain::default(),
            ready: Vec::new(),
        }
    }
    /// 接受修订号高于当前版本的实体全量基线，并冲刷可衔接的缓冲增量。
    pub fn on_full(&mut self, rev: u64) -> EntityApplied {
        if self.chain.rev.is_none_or(|v| v < rev) {
            self.ready.clear()
        }
        self.chain.full(rev, &mut self.ready)
    }
    /// 尝试按修订链追加实体增量。
    pub fn on_delta(&mut self, d: EntityDelta) -> EntityApplied {
        self.chain
            .append(d.base_rev, d.new_rev, d, self.max_pending, &mut self.ready)
    }
    /// 返回当前已接受的最新实体修订号。
    pub fn revision(&self) -> Option<u64> {
        self.chain.rev
    }
    /// 取出并清空当前已连续就绪的实体增量列表。
    pub fn take_ready(&mut self) -> Vec<EntityDelta> {
        std::mem::take(&mut self.ready)
    }
    /// 结束当前接收窗口并清空残留乱序缓冲；若存在未补齐缺口则返回 `true`。
    pub fn finish_window(&mut self) -> bool {
        let gap = !self.chain.pending.is_empty();
        self.chain.pending.clear();
        gap
    }
}
