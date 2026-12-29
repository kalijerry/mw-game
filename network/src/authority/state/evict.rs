//! 驻留满了丢哪一块。
//!
//! 走远之后每收一块都要先丢一块。逐块核对一遍驻留表要几毫秒，视距大时有两万多块，
//! 模拟线程的时间会全花在这上面，新地形就供不上。所以查一遍选出一批，按次序慢慢用，
//! 用到时再核对这一块此刻还能不能丢。

use super::AuthorityState;
use anyhow::Result;
use mw_world::ChunkPos;
use std::cmp::Reverse;
use std::collections::VecDeque;

/// 查一遍最多选出驻留的几分之一。选好之后才离开窗口、存好盘或撤掉票的区块要等下一批，
/// 批小才不会等太久；分摊到每丢一块，只相当于核对这么多块。
const PICKED_SHARE: usize = 32;

/// 先丢最久没在窗口里的，其次离玩家最远的，再按坐标升序。
type Order = (u64, Reverse<i64>, ChunkPos);

/// 一个维度里选好、还没丢的区块，先丢的在前。
#[derive(Default)]
pub(super) struct Evictable {
    /// 选中时的最后活跃时间；和现在的对不上，说明玩家回去过，这一块作废。
    picked: VecDeque<(ChunkPos, u64)>,
    /// 逐块查过几遍驻留表。
    #[cfg(test)]
    pub(super) scans: usize,
}

impl AuthorityState {
    /// 未落盘的改动、出生块、强制加载、工地或驾驶中载具留住的区块不可淘汰。
    fn evict_protected(&self, p: ChunkPos) -> bool {
        self.dirty_chunks.contains(&p)
            || self.grants.is_explicit_visible(p)
            || self.is_force_loaded(p)
            || self.crew_holds(p)
            || self.craft_holds(p)
    }

    pub(super) fn last_active(&self, p: ChunkPos) -> u64 {
        let stored = self.last_in_window.get(&p).copied().unwrap_or(0);
        match self.residency.deferred_active_ms() {
            Some(ts) if self.wildlife.is_loaded(p) => stored.max(ts),
            _ => stored,
        }
    }

    /// 给 `incoming` 腾地方该丢哪一块；没有能丢的返回 `None`。
    ///
    /// 窗口外的按 [`Order`] 取。能丢的全在窗口里时，兜底丢离活跃中心最远的。
    pub(super) fn evict_candidate(
        &mut self,
        centers: &[ChunkPos],
        incoming: ChunkPos,
    ) -> Option<ChunkPos> {
        if let Some(p) = self.next_picked() {
            return Some(p);
        }
        let farthest = self.pick_evictable(centers, incoming);
        self.next_picked().or(farthest)
    }

    /// 选好的里面第一块现在仍能丢的。它留在队首，真丢掉之后自然作废。
    fn next_picked(&mut self) -> Option<ChunkPos> {
        while let Some(&(p, stamp)) = self.evictable.picked.front() {
            if self.resident.contains(&p)
                && self.last_active(p) == stamp
                && !self.evict_protected(p)
                && !self.is_chunk_active(p)
            {
                return Some(p);
            }
            self.evictable.picked.pop_front();
        }
        None
    }

    /// 逐块查一遍驻留表，重新选一批窗口外的。返回窗口内能兜底丢掉的最远一块。
    fn pick_evictable(&mut self, centers: &[ChunkPos], incoming: ChunkPos) -> Option<ChunkPos> {
        let away = |p: ChunkPos| {
            let near = centers.iter().map(|&c| p.dist_sq(c)).min();
            near.unwrap_or_else(|| p.dist_sq(incoming))
        };
        let dims = &self.route.dims;
        let (mut outside, farthest) = self.grants.with_active_windows(
            |id| dims.current(id).dim == self.route.cur_dim,
            |is_in_window| {
                let mut outside: Vec<Order> = Vec::new();
                let mut farthest = None;
                for &p in self.resident.iter().filter(|&&p| !self.evict_protected(p)) {
                    let far = Reverse(away(p));
                    if !is_in_window(p) {
                        outside.push((self.last_active(p), far, p));
                    } else if farthest.is_none_or(|best| (far, p) < best) {
                        farthest = Some((far, p));
                    }
                }
                (outside, farthest)
            },
        );
        let most = (self.resident.len() / PICKED_SHARE).max(1);
        if outside.len() > most {
            outside.select_nth_unstable(most);
            outside.truncate(most);
        }
        outside.sort_unstable();
        self.evictable.picked = outside.into_iter().map(|(at, _, p)| (p, at)).collect();
        #[cfg(test)]
        {
            self.evictable.scans += 1;
        }
        farthest.map(|(_, p)| p)
    }

    /// 收掉驻留区块 `old`。
    pub(super) fn evict(&mut self, old: ChunkPos) -> Result<()> {
        self.update_resident(old, None)?;
        self.resident.remove(&old);
        // 常规候选离开窗口时已完成停放；仅兜底淘汰仍在活跃的块时需补停放。
        if self.wildlife.is_loaded(old) {
            self.wildlife.unload(old);
        }
        self.publications.write().unwrap().remove(&old);
        self.published_drops.remove(&old);
        self.publish_dirty.remove(&old);
        self.last_in_window.remove(&old);
        Ok(())
    }
}
