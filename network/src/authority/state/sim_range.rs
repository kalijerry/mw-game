//! 权威服局部模拟范围：`各在线玩家水平模拟半径并集 ∪ 加载票区块 ∪ 外部叠加区块`。

use super::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_drops::DropLocation;
use mw_space_walk::placed_intersects_sim_range;
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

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
    pub(super) fn effective(&self) -> &BTreeSet<ChunkPos> {
        &self.effective
    }
}

impl AuthorityState {
    /// 替换当前维度叠加的外部强制加载区块集合（与加载票区块取并集）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_forced_sim_chunks(&mut self, chunks: BTreeSet<ChunkPos>) {
        self.forced_sim_chunks
            .set_manual(chunks, self.load_tickets.forced_chunks());
    }

    /// 读取当前维度生效的强制模拟区块集合（加载票区块 ∪ 外部叠加项）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn forced_sim_chunks(&self) -> &BTreeSet<ChunkPos> {
        self.forced_sim_chunks.effective()
    }

    /// 按当前维度的加载票区块刷新 `forced_sim_chunks`（保留外部叠加项）。
    pub(in crate::authority) fn sync_forced_sim_chunks(&mut self) {
        self.forced_sim_chunks
            .sync(self.load_tickets.forced_chunks());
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
            .filter(|(id, _)| self.dims.current(*id).dim == self.cur_dim)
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
        let dim = self.cur_dim.as_str();
        let now_ms = self.world.now_ms();
        let occupied: BTreeSet<u32> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim == self.cur_dim)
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
    pub(in crate::authority) fn sync_drop_sim_gate(&self) {
        let (active_chunks, active_spaces) = match self.sim_range() {
            Some(range) => {
                let active = self
                    .world
                    .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                    .map(|(_, snap)| {
                        range
                            .pick(|span| snap.chunks.range(span).map(|(&c, _)| c))
                            .into_iter()
                            .chain(range.forced().iter().copied())
                            .map(|c| [c.x, c.y, c.z])
                            .collect()
                    })
                    .unwrap_or_else(|| range.active_pos_set([]));
                (Some(active), Some(self.active_drop_spaces(&range)))
            }
            None => (None, None),
        };
        self.drop_sim_gate
            .set_active_all(active_chunks, active_spaces);
    }

    /// 按当前有效模拟范围推进环境与生物台账。
    pub(in crate::authority) fn step_wildlife(&mut self) -> Result<()> {
        let sim = self.sim_range();
        self.wildlife
            .tick_in(self.world.tick_ms().into(), sim.as_ref())
    }
}
