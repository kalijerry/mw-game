//! 服务端区块活跃判定（视野窗口 ∪ 强制加载）、即时停放/唤醒对账与 LRU 游戏时间记录。

use super::AuthorityState;
use crate::authority::grants::ActiveWindowKey;
use mw_world::ChunkPos;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResidencyKey {
    window: ActiveWindowKey,
    force_rev: u64,
    ticket_rev: (u64, u64),
}

/// 驻留对账增量缓存：窗口、强制加载和票据都没变时，只核对新进入发布表的区块。
#[derive(Default)]
pub(super) struct ResidencyCache {
    last_key: Option<ResidencyKey>,
    force_rev: u64,
    /// 跳过全量扫描时已活跃区块应有的最后活跃游戏时间，供全扫和淘汰读取/补写。
    deferred_active_ms: Option<u64>,
    fresh: Vec<ChunkPos>,
}

impl ResidencyCache {
    pub(super) fn note_added(&mut self, pos: ChunkPos) {
        self.fresh.push(pos);
    }

    pub(super) fn deferred_active_ms(&self) -> Option<u64> {
        self.deferred_active_ms
    }
}

impl AuthorityState {
    /// 当前维度中所有活跃玩家视野窗口的中心区块（确定性升序）。
    pub(in crate::authority) fn active_centers(&self) -> Vec<ChunkPos> {
        let dim = &self.route.cur_dim;
        self.grants
            .active_centers_in(|id| self.route.dims.current(id).dim == *dim)
    }

    /// 区块在当前维度是否处于强制加载集合（含 #2774 加载票）。
    pub(in crate::authority) fn is_force_loaded(&self, pos: ChunkPos) -> bool {
        self.force_loaded.contains(&pos) || self.load_tickets.is_protected(pos)
    }

    /// 设置或取消当前维度的强制加载标记（为 #2774 与测试预留），并立即对账停放/唤醒。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_force_loaded(&mut self, pos: ChunkPos, enabled: bool) {
        let changed = if enabled {
            self.force_loaded.insert(pos)
        } else {
            self.force_loaded.remove(&pos)
        };
        if changed {
            self.residency.force_rev = self.residency.force_rev.wrapping_add(1);
            self.reconcile_residency();
        }
    }

    /// 区块在当前维度是否应保持活跃（位于任一玩家视野窗口内，或被强制加载）。
    pub(in crate::authority) fn is_chunk_active(&self, pos: ChunkPos) -> bool {
        if self.is_force_loaded(pos) {
            return true;
        }
        let dim = &self.route.cur_dim;
        self.grants
            .in_active_window(pos, |id| self.route.dims.current(id).dim == *dim)
    }

    /// 对账当前维度的活跃集与最近使用游戏时间戳：
    /// - 窗口、强制加载与票据未变时，只处理自上次对账以来新装入的区块，并记下最新活跃时刻；
    /// - 发生变化时全量对账，并先把延迟的活跃时刻补写给离开窗口的活跃区块，保持淘汰次序一致。
    pub(in crate::authority) fn reconcile_residency(&mut self) {
        let now_ms = self.world.now_ms();
        let dim = self.route.cur_dim.clone();
        let dims = &self.route.dims;
        let key = ResidencyKey {
            window: self
                .grants
                .active_window_key(|id| dims.current(id).dim == dim),
            force_rev: self.residency.force_rev,
            ticket_rev: self.load_tickets.state_rev(),
        };
        if self.residency.last_key.as_ref() == Some(&key) {
            self.reconcile_fresh(&dim, now_ms);
            self.residency.deferred_active_ms = Some(
                self.residency
                    .deferred_active_ms
                    .map_or(now_ms, |prev| prev.max(now_ms)),
            );
            return;
        }
        self.dim.residency.fresh.clear();
        let prev_active_ms = self.dim.residency.deferred_active_ms.take();
        let resident: Vec<ChunkPos> = self
            .publications
            .read()
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default();
        let mut loaded = self.dim.wildlife.loaded().peekable();
        let last_in_window = &mut self.dim.last_in_window;
        let force_loaded = &self.dim.force_loaded;
        let load_tickets = &self.dim.load_tickets;
        let (to_park, to_wake) = self.grants.with_active_windows(
            |id| dims.current(id).dim == dim,
            |is_in_window| {
                let active = |pos: ChunkPos| {
                    force_loaded.contains(&pos)
                        || load_tickets.is_protected(pos)
                        || is_in_window(pos)
                };
                let mut to_park = Vec::new();
                let mut to_wake = Vec::new();
                let mut unseen = Vec::new();
                let mut stamps = last_in_window.iter_mut().peekable();
                // 驻留、活跃和时间戳都按坐标升序。每个坐标只查一次窗口，停放与唤醒仍分两批执行。
                for pos in resident {
                    while let Some(other) = loaded.next_if(|&c| c < pos) {
                        if !active(other) {
                            to_park.push(other);
                        }
                    }
                    let awake = loaded.next_if_eq(&pos).is_some();
                    if !active(pos) {
                        if awake {
                            if let Some(prev_ms) = prev_active_ms {
                                while stamps.next_if(|(p, _)| **p < pos).is_some() {}
                                if let Some((_, stamp)) = stamps.next_if(|(p, _)| **p == pos) {
                                    *stamp = (*stamp).max(prev_ms);
                                } else {
                                    unseen.push((pos, prev_ms));
                                }
                            }
                            to_park.push(pos);
                        }
                        continue;
                    }
                    if !awake {
                        to_wake.push(pos);
                    }
                    while stamps.next_if(|(p, _)| **p < pos).is_some() {}
                    if let Some((_, stamp)) = stamps.next_if(|(p, _)| **p == pos) {
                        *stamp = now_ms;
                    } else {
                        unseen.push((pos, now_ms));
                    }
                }
                to_park.extend(loaded.filter(|&c| !active(c)));
                last_in_window.extend(unseen);
                (to_park, to_wake)
            },
        );
        for pos in to_park {
            self.wildlife.unload(pos);
        }
        for pos in to_wake {
            self.wildlife.load(pos);
        }
        self.residency.last_key = Some(key);
    }

    fn reconcile_fresh(&mut self, dim: &mw_worldgen::dimension::DimensionId, now_ms: u64) {
        let mut fresh = std::mem::take(&mut self.residency.fresh);
        if fresh.is_empty() {
            return;
        }
        fresh.sort_unstable();
        fresh.dedup();
        let Ok(pubs) = self.publications.read() else {
            return;
        };
        let force_loaded = &self.force_loaded;
        let load_tickets = &self.load_tickets;
        let dims = &self.route.dims;
        let wildlife = &self.wildlife;
        let (to_park, to_wake, to_stamp) = self.grants.with_active_windows(
            |id| dims.current(id).dim == *dim,
            |is_in_window| {
                let mut to_park = Vec::new();
                let mut to_wake = Vec::new();
                let mut to_stamp = Vec::new();
                for pos in fresh {
                    if !pubs.contains_key(&pos) {
                        continue;
                    }
                    let active = force_loaded.contains(&pos)
                        || load_tickets.is_protected(pos)
                        || is_in_window(pos);
                    let awake = wildlife.is_loaded(pos);
                    if !active {
                        if awake {
                            to_park.push(pos);
                        }
                        continue;
                    }
                    if !awake {
                        to_wake.push(pos);
                    }
                    to_stamp.push(pos);
                }
                (to_park, to_wake, to_stamp)
            },
        );
        drop(pubs);
        for pos in to_stamp {
            self.last_in_window.insert(pos, now_ms);
        }
        for pos in to_park {
            self.wildlife.unload(pos);
        }
        for pos in to_wake {
            self.wildlife.load(pos);
        }
    }
}
