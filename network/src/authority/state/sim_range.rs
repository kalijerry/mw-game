//! 权威服局部模拟范围：`各在线玩家水平模拟半径并集 ∪ 外部强制加载区块集合`。
//!
//! 预留强制加载区块接口给加载票系统（#2774），不在此实现票据存储或命令。

use super::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_drops::DropLocation;
use mw_space_walk::placed_intersects_sim_range;
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

impl AuthorityState {
    /// 替换当前维度叠加的外部强制加载区块集合（集合内区块在模拟范围外仍参与局部模拟）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_forced_sim_chunks(&mut self, chunks: BTreeSet<ChunkPos>) {
        self.forced_sim_chunks = chunks;
    }

    /// 读取当前维度叠加的外部强制加载区块集合。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn forced_sim_chunks(&self) -> &BTreeSet<ChunkPos> {
        &self.forced_sim_chunks
    }

    /// 计算当前维度的有效局部模拟范围。
    ///
    /// - 存在当前维度在线玩家或外部强制加载区块时，返回 `玩家水平模拟半径并集 ∪ 强制加载区块`。
    /// - 正式区域服（`grants.regional()`）在无玩家且无强制块时返回空范围，冻结局部模拟。
    /// - 非区域测试宿主在无玩家且无强制块时返回 `None`，保留现有直驱测试语义。
    pub(in crate::authority) fn sim_range(&self) -> Option<SimRange> {
        let centers: Vec<ChunkPos> = self
            .online_positions()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim == self.cur_dim)
            .map(|(_, feet)| {
                let [x, y, z] = feet.map(|v| v.floor() as Coord);
                BlockPos::new(x, y, z).chunk()
            })
            .collect();
        if centers.is_empty() && self.forced_sim_chunks.is_empty() {
            return self.grants.regional().then(SimRange::empty);
        }
        Some(SimRange::new(
            centers,
            u32::from(self.grants.sim_distance()),
            self.forced_sim_chunks.clone(),
        ))
    }

    /// 计算当前维度内允许推进掉落物物理的附着空间集合（有人乘载 ∪ 外层几何与模拟范围相交）。
    fn active_drop_spaces(&self, range: &SimRange) -> BTreeSet<DropLocation> {
        let dim = self.cur_dim.as_str();
        let now_ms = self.world.now_ms();
        let occupied: BTreeSet<u32> = self
            .online_positions()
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
                let loaded = self
                    .world
                    .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                    .map(|(_, snap)| snap.chunks.keys().copied().collect::<Vec<_>>())
                    .unwrap_or_default();
                (
                    Some(range.active_pos_set(loaded)),
                    Some(self.active_drop_spaces(&range)),
                )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_sim_chunks_hook_unions_into_sim_range() {
        let mut set = mw_runtime::ModuleSet::new();
        let blocks =
            std::sync::Arc::new(mw_world::NameTable::from_names(vec!["base:air".to_owned()]));
        set.add(crate::authority::terrain::TerrainModule::new(
            (*blocks).clone(),
            std::collections::BTreeMap::new(),
        ));
        let world = set
            .build(mw_runtime::WorldConfig {
                tick_ms: 50,
                threads: 1,
                ..Default::default()
            })
            .unwrap();
        let items = std::sync::Arc::new(mw_world::NameTable::from_names(vec![]));
        let pubs = std::sync::Arc::new(std::sync::RwLock::new(std::collections::BTreeMap::new()));
        let mut st = AuthorityState::for_test(
            world,
            blocks,
            items,
            pubs,
            std::collections::BTreeMap::new(),
        );
        let far = ChunkPos::new(20, 0, -15);
        assert!(st.forced_sim_chunks().is_empty());
        assert!(st.sim_range().is_none());
        st.set_forced_sim_chunks(BTreeSet::from([far]));
        assert_eq!(st.forced_sim_chunks().len(), 1);
        let range = st.sim_range().expect("forced chunk activates sim range");
        assert!(range.contains(far));
        assert!(!range.contains(ChunkPos::new(0, 0, 0)));
    }
}
