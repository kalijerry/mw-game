//! 只为每项光照任务登记一个阻塞位置。收到通知后仍由派工处核对当前世界和所有依赖。

use super::{ChunkPos, ChunkStreamer};
use std::collections::{BTreeMap, HashMap};
use std::ops::Bound::{Excluded, Unbounded};

/// 超额的仍走原提示和分帧扫描，不因索引容量丢掉任务。
const LIMIT: usize = 8192;
const RETRY: usize = 16;

/// 光照排队的累计工作量，不包含工作线程里的传播计算。
#[derive(Default, Clone, Copy, Debug)]
pub struct LightWork {
    /// 参与优先级计算的候选数。
    pub ranked: u64,
    /// 实际进入冲突和依赖检查的候选数。
    pub scanned: u64,
    /// 因依赖变化重新进入候选集的次数。
    pub woken: u64,
    /// 唤醒后发现还有依赖，重新挂起的次数。
    pub reblocked: u64,
    /// 轮转兜底重查次数。
    pub retries: u64,
    /// 当前挂起的任务数。
    pub parked: usize,
    /// 同时挂起的任务数峰值。
    pub peak: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Need {
    Terrain(ChunkPos),
    Sky(ChunkPos),
}

impl Need {
    /// 地形依赖在周围一圈，天光依赖在上方两层。以依赖块反推候选的位置，各用 27 位。
    fn base(self) -> ChunkPos {
        match self {
            Self::Terrain(n) => n.offset([-1, -1, -1]),
            Self::Sky(n) => n.offset([-1, -2, -1]),
        }
    }

    fn bit(self, p: ChunkPos) -> u32 {
        let b = self.base();
        1 << ((p.x - b.x) + 3 * (p.z - b.z) + 9 * (p.y - b.y))
    }
}

#[derive(Default)]
pub(super) struct LightWait {
    /// 只为可检查的候选排序。值记录是否刚被依赖唤醒，供统计复核结果。
    pub(super) ready: BTreeMap<ChunkPos, bool>,
    parked: BTreeMap<ChunkPos, Need>,
    by_need: HashMap<Need, u32>,
    cursor: Option<ChunkPos>,
    frames: u8,
    pub(super) wakeups: bool,
    pub(super) work: LightWork,
}

impl LightWait {
    pub(super) fn contains(&self, p: &ChunkPos) -> bool {
        self.ready.contains_key(p) || (self.has_parked() && self.parked.contains_key(p))
    }

    pub(super) fn has_parked(&self) -> bool {
        !self.parked.is_empty()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.ready.is_empty() && self.parked.is_empty()
    }

    #[cfg(test)]
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// 全部区块都已卸载，没有要算光的了。开关和累计工作量保留。
    pub(super) fn forget_all(&mut self) {
        self.ready.clear();
        self.parked.clear();
        self.by_need.clear();
        self.cursor = None;
    }

    /// 新块、替换和编辑都会标脏。撤销自己的旧等待，唤醒等此处地形的任务。
    pub(super) fn insert(&mut self, p: ChunkPos) {
        self.ready.insert(p, false);
        if self.has_parked() {
            self.cancel(p);
            self.wake(Need::Terrain(p));
        }
    }

    pub(super) fn extend(&mut self, dirty: Vec<ChunkPos>) {
        for p in dirty {
            self.insert(p);
        }
    }

    /// 卸载后，上方的旧天光依赖可能已不再需要。
    pub(super) fn remove(&mut self, p: &ChunkPos) {
        self.ready.remove(p);
        if self.has_parked() {
            self.cancel(*p);
            self.lit(*p);
        }
    }

    pub(super) fn lit(&mut self, p: ChunkPos) {
        if self.has_parked() {
            self.wake(Need::Sky(p));
        }
    }

    pub(super) fn park(&mut self, p: ChunkPos, n: ChunkPos, sky: bool) -> usize {
        if !self.wakeups || self.parked.len() >= LIMIT {
            return 0;
        }
        let need = if sky { Need::Sky(n) } else { Need::Terrain(n) };
        let Some(woken) = self.ready.remove(&p) else {
            return 0;
        };
        self.work.reblocked += u64::from(woken);
        self.parked.insert(p, need);
        *self.by_need.entry(need).or_default() |= need.bit(p);
        self.work.peak = self.work.peak.max(self.parked.len());
        1
    }

    fn cancel(&mut self, p: ChunkPos) {
        let Some(need) = self.parked.remove(&p) else {
            return;
        };
        if let Some(bits) = self.by_need.get_mut(&need) {
            *bits &= !need.bit(p);
            if *bits == 0 {
                self.by_need.remove(&need);
            }
        }
    }

    fn wake(&mut self, need: Need) {
        let Some(mut bits) = self.by_need.remove(&need) else {
            return;
        };
        while bits != 0 {
            let i = bits.trailing_zeros() as i32;
            bits &= bits - 1;
            let p = need.base().offset([i % 3, i / 9, i / 3 % 3]);
            if self.parked.remove(&p).is_some() {
                self.ready.insert(p, true);
                self.work.woken += 1;
            }
        }
    }

    /// 允许调用方直接改世界。即使没有装卸通知，也按坐标轮转，每八帧最多重查一小段。
    pub(super) fn retry(&mut self) {
        if self.parked.is_empty() {
            return;
        }
        self.frames = self.frames.wrapping_add(1);
        if self.frames % 8 != 0 {
            return;
        }
        let start = self.cursor.map_or(Unbounded, Excluded);
        let mut iter = self.parked.range((start, Unbounded));
        let retry: [_; RETRY] = std::array::from_fn(|_| iter.next().map(|(&p, _)| p));
        self.cursor = retry[RETRY - 1];
        for p in retry.into_iter().flatten() {
            self.cancel(p);
            self.ready.insert(p, false);
            self.work.retries += 1;
        }
    }
}

impl ChunkStreamer {
    /// 试用按依赖唤醒的调度策略。默认仍用提示逐帧复核，关闭时待查任务全部归队。
    pub fn set_light_wakeups(&mut self, enabled: bool) {
        let queue = &mut self.waiting_light;
        queue.wakeups = enabled;
        if !enabled {
            for p in std::mem::take(&mut queue.parked).into_keys() {
                queue.ready.insert(p, false);
            }
            queue.by_need.clear();
        }
    }

    /// 当前区块流的光照候选数量、唤醒与兜底复查累计数。
    pub fn light_work(&self) -> LightWork {
        LightWork {
            parked: self.waiting_light.parked.len(),
            ..self.waiting_light.work
        }
    }

    /// 移动、改视距、改观察点或加载票后，原来要等的地形可能已移出范围。
    pub(super) fn recheck_light_range(&mut self) {
        if self.waiting_light.parked.is_empty() || self.source.deferred() {
            return;
        }
        let expired: Vec<_> = self
            .waiting_light
            .by_need
            .keys()
            .filter(|&&need| matches!(need, Need::Terrain(p) if !self.within(p, 0)))
            .copied()
            .collect();
        for need in expired {
            self.waiting_light.wake(need);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::Coord;

    fn enabled_queue() -> LightWait {
        LightWait {
            wakeups: true,
            ..LightWait::default()
        }
    }

    #[test]
    fn each_dependency_releases_only_its_own_positions() {
        let n = ChunkPos::new(-5_000_000_000, 8, 5_000_000_000);
        for sky in [false, true] {
            let mut q = enabled_queue();
            let mut count = 0;
            for y in if sky { -2..=-1 } else { -1..=1 } {
                for x in -1..=1 {
                    for z in -1..=1 {
                        let p = n.offset([x, y, z]);
                        if p != n {
                            q.insert(p);
                            assert_eq!(q.park(p, n, sky), 1);
                            count += 1;
                        }
                    }
                }
            }
            let removed = n.offset([0, -1, 0]);
            q.remove(&removed);
            if sky {
                q.insert(n);
                assert!(q.ready.remove(&n).is_some());
                assert!(q.ready.is_empty());
                q.lit(n);
            } else {
                q.lit(n);
                assert!(q.ready.is_empty());
                q.insert(n);
                assert!(q.ready.remove(&n).is_some());
            }
            assert!(!q.contains(&removed));
            assert_eq!(q.ready.len(), count - 1);
            assert!(q.parked.is_empty() && q.by_need.is_empty());
        }
    }

    #[test]
    fn full_index_keeps_overflow_ready_and_rotates_retries() {
        let mut q = enabled_queue();
        for x in 0..=LIMIT {
            let p = ChunkPos::new(x as Coord, 0, 0);
            q.insert(p);
            q.park(p, p.offset([0, 1, 0]), true);
        }
        assert_eq!(q.parked.len(), LIMIT);
        assert_eq!(q.ready.len(), 1);
        for _ in 0..8 {
            q.retry();
        }
        assert_eq!(q.ready.len(), RETRY + 1);
        assert_eq!(q.by_need.len(), LIMIT - RETRY);
        for _ in 0..8 {
            q.retry();
        }
        assert_eq!(q.ready.len(), RETRY * 2 + 1);
    }
}
