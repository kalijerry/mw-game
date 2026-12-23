//! 权威服加载票与强制模拟区块测试：拆自 `sim_range.rs` 以控制单文件行数。

use super::AuthorityState;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

#[test]
fn forced_sim_chunks_hook_unions_into_sim_range() {
    let mut set = mw_runtime::ModuleSet::new();
    let blocks = std::sync::Arc::new(mw_world::NameTable::from_names(vec!["base:air".to_owned()]));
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
    let mut st = super::residency_tests::build_state([12, 1]).unwrap();
    st.grants
        .grant_command(super::residency_tests::PLAYER, CommandPerm::Admin);
    st.grants.set_sim_distance(4);
    super::residency_tests::move_to(&mut st, ChunkPos::new(0, 0, 0));
    (st, super::residency_tests::TICKET)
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
