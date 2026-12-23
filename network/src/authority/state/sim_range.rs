//! 权威服局部模拟范围：`各在线玩家水平模拟半径并集 ∪ 加载票区块 ∪ 外部叠加区块`。

use super::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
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
            .online_positions()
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

    /// 按当前有效模拟范围同步掉落物门控集合。
    pub(in crate::authority) fn sync_drop_sim_gate(&self) {
        let active = self.sim_range().map(|range| {
            let loaded = self
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map(|(_, snap)| snap.chunks.keys().copied().collect::<Vec<_>>())
                .unwrap_or_default();
            range.active_pos_set(loaded)
        });
        self.drop_sim_gate.set_active(active);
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

    fn make_state() -> (AuthorityState, [u8; 32]) {
        use crate::authority::grants::CommandPerm;
        let mut st = super::super::residency_tests::build_state([12, 1]).unwrap();
        st.grants
            .grant_command(super::super::residency_tests::PLAYER, CommandPerm::Admin);
        st.grants.set_sim_distance(4);
        super::super::residency_tests::move_to(&mut st, ChunkPos::new(0, 0, 0));
        (st, super::super::residency_tests::TICKET)
    }

    #[test]
    fn ticketed_chunk_simulates_beyond_sim_distance_and_freezes_after_removal() {
        use crate::authority::exec_srv::execute_server_command;
        use crate::authority::srv_cmd::ServerCommand;
        let (mut st, ticket) = make_state();
        let (ticketed, unticketed, manual) = (
            ChunkPos::new(10, 0, 0),
            ChunkPos::new(-10, 0, 0),
            ChunkPos::new(20, 0, 0),
        );
        let centers = st.active_centers();
        st.install_with_limit(ticketed, mw_world::Chunk::default(), 64, &centers)
            .unwrap();
        st.install_with_limit(unticketed, mw_world::Chunk::default(), 64, &centers)
            .unwrap();
        let to_mm = |c: ChunkPos| [c.x * 16_000 + 8_000, 8_000, c.z * 16_000 + 8_000];
        let id_t = st
            .wildlife
            .spawn_actor_for_test("base:wanderer", to_mm(ticketed));
        let id_u = st
            .wildlife
            .spawn_actor_for_test("base:wanderer", to_mm(unticketed));
        let pose_of = |st: &AuthorityState, id: u64| {
            st.wildlife
                .actor_ledger_for_test()
                .0
                .into_iter()
                .find(|r| r.0 == id)
                .unwrap()
                .2
        };

        st.set_forced_sim_chunks(BTreeSet::from([manual]));
        let add = ServerCommand::parse("/forceload add 10 0 0 0 0").unwrap();
        execute_server_command(
            &mut st,
            &ticket,
            mw_session::OpId(10),
            "/forceload add 10 0 0 0 0",
            &add,
        )
        .unwrap();
        assert!(st.forced_sim_chunks().contains(&ticketed));
        assert!(st.forced_sim_chunks().contains(&manual));
        assert!(!st.forced_sim_chunks().contains(&unticketed));

        let (before_t, before_u) = (pose_of(&st, id_t), pose_of(&st, id_u));
        let range = st.sim_range().expect("sim range active");
        assert!(range.contains(ticketed) && !range.contains(unticketed));
        for _ in 0..80 {
            st.step_world().unwrap();
            st.step_wildlife().unwrap();
        }
        let (after_t, after_u) = (pose_of(&st, id_t), pose_of(&st, id_u));
        assert_ne!(after_t, before_t, "有票区块超模拟距离后局部模拟应照常推进");
        assert_eq!(after_u, before_u, "无票区块超模拟距离后仍应冻结");

        let rm = ServerCommand::parse("/forceload remove 10 0 0").unwrap();
        execute_server_command(
            &mut st,
            &ticket,
            mw_session::OpId(11),
            "/forceload remove 10 0 0",
            &rm,
        )
        .unwrap();
        assert!(!st.forced_sim_chunks().contains(&ticketed));
        assert!(st.forced_sim_chunks().contains(&manual));
        assert!(!st.sim_range().unwrap().contains(ticketed));
        for _ in 0..80 {
            st.step_world().unwrap();
            st.step_wildlife().unwrap();
        }
        assert_eq!(pose_of(&st, id_t), after_t, "撤票后应恢复冻结");
    }

    #[test]
    fn extra_dimension_forced_sim_chunks_are_isolated_per_dimension() {
        let (mut st, _) = make_state();
        let dim = mw_worldgen::dimension::DimensionId::parse("base:nether").unwrap();
        let names = mw_world::NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
        let mut set = mw_runtime::ModuleSet::new();
        set.add(crate::authority::terrain::TerrainModule::new(
            names,
            Default::default(),
        ));
        let extra_world = set.build(mw_runtime::WorldConfig::default()).unwrap();
        let mut extra_tickets = crate::authority::load_tickets::TicketHost::default();
        let (main_c, extra_c) = (ChunkPos::new(5, 0, 5), ChunkPos::new(9, 0, 9));
        extra_tickets
            .add(mw_world::TicketSource::Internal, 3, extra_c, 0, 0, None, 0)
            .unwrap();
        st.load_tickets
            .add(mw_world::TicketSource::Internal, 1, main_c, 0, 0, None, 0)
            .unwrap();
        st.sync_forced_sim_chunks();
        st.add_extra_dim_for_test(dim.clone(), extra_world, extra_tickets);

        assert!(st.forced_sim_chunks().contains(&main_c));
        assert!(!st.forced_sim_chunks().contains(&extra_c));
        st.in_dim(&dim, |s| {
            assert!(s.forced_sim_chunks().contains(&extra_c));
            assert!(!s.forced_sim_chunks().contains(&main_c));
        })
        .unwrap();
        assert!(st.forced_sim_chunks().contains(&main_c));
        assert!(!st.forced_sim_chunks().contains(&extra_c));
    }
}
