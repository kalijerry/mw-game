//! 权威服局部模拟范围：`各在线玩家水平模拟半径并集 ∪ 加载票区块 ∪ 外部叠加区块`。

use super::AuthorityState;
use crate::authority::terrain::{TerrainEvent, TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_drops::DropLocation;
use mw_space_walk::placed_intersects_sim_range;
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

#[derive(Default)]
enum DropGateState {
    #[default]
    Unset,
    Unbounded,
    Bounded {
        terrain_rev: u64,
        spaces: BTreeSet<DropLocation>,
    },
}

/// 缓存当前维度的 `SimRange::pick` 与地形活跃集，避免同拍或静止跨拍时重复扫描与分配。
#[derive(Default)]
pub(in crate::authority) struct SimCache {
    key: Option<SimRange>,
    terrain_cursor: Option<u64>,
    terrain_len: usize,
    terrain_picked: Vec<ChunkPos>,
    terrain_active: BTreeSet<[Coord; 3]>,
    terrain_active_rev: u64,
    drop_gate: DropGateState,
}

impl SimCache {
    /// 刷新 `terrain_picked` 与 `terrain_active`；仅当模拟范围键、地形驻留数或流水中的
    /// 装卸事件变化时才重新调用 `SimRange::pick`。
    pub(in crate::authority) fn refresh_terrain(
        &mut self,
        sim: Option<&SimRange>,
        terrain: &TerrainSnapshot,
    ) {
        let Some(range) = sim else {
            if self.key.take().is_some() || !self.terrain_active.is_empty() {
                self.terrain_picked.clear();
                self.terrain_active.clear();
                self.terrain_active_rev = self.terrain_active_rev.wrapping_add(1);
            }
            self.terrain_cursor = None;
            self.terrain_len = 0;
            return;
        };
        let end = terrain.log.end();
        let len = terrain.chunks.len();
        let key_same = self.key.as_ref() == Some(range);
        if key_same && end != 0 && self.terrain_len == len {
            let residency_unchanged = self.terrain_cursor.and_then(|prev| {
                if prev == end {
                    return Some(true);
                }
                terrain.log.since(prev).map(|mut it| {
                    !it.any(|ev| matches!(ev, TerrainEvent::Mounted(_) | TerrainEvent::Dropped(_)))
                })
            });
            if residency_unchanged == Some(true) {
                self.terrain_cursor = Some(end);
                return;
            }
        }
        let picked = range.pick(|span| terrain.chunks.range(span).map(|(&c, _)| c));
        let active: BTreeSet<[Coord; 3]> = picked
            .iter()
            .copied()
            .chain(range.forced().iter().copied())
            .map(|c| [c.x, c.y, c.z])
            .collect();
        if !key_same {
            self.key = Some(range.clone());
        }
        self.terrain_cursor = (end != 0).then_some(end);
        self.terrain_len = len;
        if self.terrain_active_rev == 0 || self.terrain_active != active {
            self.terrain_active = active;
            self.terrain_active_rev = self.terrain_active_rev.wrapping_add(1);
        }
        self.terrain_picked = picked;
    }

    fn set_fallback(&mut self, range: SimRange) {
        let active = range.active_pos_set([]);
        self.key = Some(range);
        self.terrain_cursor = None;
        self.terrain_len = 0;
        self.terrain_picked.clear();
        if self.terrain_active_rev == 0 || self.terrain_active != active {
            self.terrain_active = active;
            self.terrain_active_rev = self.terrain_active_rev.wrapping_add(1);
        }
    }

    pub(in crate::authority) fn terrain_picked(&self) -> &[ChunkPos] {
        &self.terrain_picked
    }

    pub(in crate::authority) fn terrain_active(&self) -> &BTreeSet<[Coord; 3]> {
        &self.terrain_active
    }
}

/// 维护当前维度加载票区块与外部手动叠加项的并集，避免票据同步覆盖手动设置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::authority) struct ForcedSim {
    manual: BTreeSet<ChunkPos>,
    effective: BTreeSet<ChunkPos>,
}

impl ForcedSim {
    /// 替换外部手动叠加的强制模拟区块集合，并与当前加载票区块重新求并。
    pub(super) fn set_manual(&mut self, manual: BTreeSet<ChunkPos>, tickets: &BTreeSet<ChunkPos>) {
        self.manual = manual;
        self.sync(tickets);
    }

    /// 按最新加载票区块刷新有效集合（保留外部手动叠加项）；集合未变时不重分配。
    pub(super) fn sync(&mut self, tickets: &BTreeSet<ChunkPos>) {
        if tickets.is_empty() && self.manual.is_empty() {
            self.effective.clear();
            return;
        }
        if self.manual.is_empty() {
            if self.effective != *tickets {
                self.effective.clone_from(tickets);
            }
            return;
        }
        let mut next = tickets.clone();
        next.extend(self.manual.iter().copied());
        if self.effective != next {
            self.effective = next;
        }
    }

    /// 当前生效的强制模拟区块集合。
    pub(in crate::authority) fn effective(&self) -> &BTreeSet<ChunkPos> {
        &self.effective
    }
}

impl AuthorityState {
    /// 替换当前维度叠加的外部强制加载区块集合（与加载票区块取并集）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_forced_sim_chunks(&mut self, chunks: BTreeSet<ChunkPos>) {
        self.dim
            .forced_sim_chunks
            .set_manual(chunks, self.dim.load_tickets.forced_chunks());
    }

    /// 读取当前维度生效的强制模拟区块集合（加载票区块 ∪ 外部叠加项）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn forced_sim_chunks(&self) -> &BTreeSet<ChunkPos> {
        self.forced_sim_chunks.effective()
    }

    /// 按当前维度的加载票区块刷新 `forced_sim_chunks`（保留外部叠加项）。
    pub(in crate::authority) fn sync_forced_sim_chunks(&mut self) {
        self.dim
            .forced_sim_chunks
            .sync(self.dim.load_tickets.forced_chunks());
    }

    /// 计算当前维度的有效局部模拟范围。
    ///
    /// - 存在当前维度在线玩家或外部强制加载区块时，返回 `玩家水平模拟半径并集 ∪ 强制加载区块`。
    /// - 正式区域服（`grants.regional()`）在无玩家且无强制块时返回空范围，冻结局部模拟。
    /// - 非区域测试宿主在无玩家且无强制块时返回 `None`，保留现有直驱测试语义。
    pub(in crate::authority) fn sim_range(&self) -> Option<SimRange> {
        let centers: Vec<ChunkPos> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .map(|(_, feet)| {
                let [x, y, z] = feet.map(|v| v.floor() as Coord);
                BlockPos::new(x, y, z).chunk()
            })
            .collect();
        let forced = self.forced_sim_chunks.effective();
        if centers.is_empty() && forced.is_empty() {
            return self.grants.regional().then(SimRange::empty);
        }
        Some(SimRange::new(
            centers,
            u32::from(self.grants.sim_distance()),
            forced.clone(),
        ))
    }

    /// 计算当前维度内允许推进掉落物物理的附着空间集合（有人乘载 ∪ 外层几何与模拟范围相交）。
    fn active_drop_spaces(&self, range: &SimRange) -> BTreeSet<DropLocation> {
        let dim = self.route.cur_dim.as_str();
        let now_ms = self.world.now_ms();
        if self.decks.all(now_ms).next().is_none() {
            return BTreeSet::new();
        }
        let occupied: BTreeSet<u32> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .filter_map(|(id, _)| self.aboard(id).map(|a| a.space))
            .collect();
        self.decks
            .all(now_ms)
            .filter(|&(space_id, deck)| {
                occupied.contains(&space_id)
                    || placed_intersects_sim_range(
                        deck.placed,
                        self.decks.craft_bounds(space_id),
                        range,
                    )
            })
            .map(|(space_id, _)| DropLocation::in_space(dim, space_id))
            .collect()
    }

    /// 按当前有效模拟范围同步掉落物门控集合（主世界区块与附着空间原子更新）。
    pub(in crate::authority) fn sync_drop_sim_gate(&mut self) {
        let Some(range) = self.sim_range() else {
            self.sim_cache.refresh_terrain(
                None,
                &TerrainSnapshot {
                    placements: 0,
                    chunks: Default::default(),
                    log: Default::default(),
                },
            );
            if !matches!(self.sim_cache.drop_gate, DropGateState::Unbounded) {
                self.drop_sim_gate.set_active_all(None, None);
                self.sim_cache.drop_gate = DropGateState::Unbounded;
            }
            return;
        };
        match self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) {
            Some((_, terrain)) => self.dim.sim_cache.refresh_terrain(Some(&range), terrain),
            None => self.sim_cache.set_fallback(range.clone()),
        }
        let active_spaces = self.active_drop_spaces(&range);
        let rev = self.sim_cache.terrain_active_rev;
        let unchanged = matches!(
            &self.sim_cache.drop_gate,
            DropGateState::Bounded { terrain_rev, spaces }
                if *terrain_rev == rev && *spaces == active_spaces
        );
        if !unchanged {
            self.drop_sim_gate.set_active_all(
                Some(self.sim_cache.terrain_active.clone()),
                Some(active_spaces.clone()),
            );
            self.sim_cache.drop_gate = DropGateState::Bounded {
                terrain_rev: rev,
                spaces: active_spaces,
            };
        }
    }

    /// 按当前有效模拟范围推进环境与生物台账。
    pub(in crate::authority) fn step_wildlife(&mut self) -> Result<()> {
        let sim = self.sim_range();
        self.dim
            .wildlife
            .tick_in(self.dim.world.tick_ms().into(), sim.as_ref())
    }
}
