//! 主维度与额外维度统一推进管线及 `DimensionState` 隔离回归测试。

use super::tick;
use crate::authority::circuit::CircuitHost;
use crate::authority::decks::fall_tests::{
    add_vacuum_ring, build_host, find_sand_u, space_block, SAND,
};
use crate::authority::factory::FactoryHost;
use crate::authority::pack_wire;
use crate::authority::state::{refresh_publications, AuthorityState};
use crate::authority::terrain::TerrainModule;
use mw_coord::coord;
use mw_factory_host::{cover_item, CoverWant};
use mw_runtime::{MemoryStore, ModuleSet, PackPlan, WorldConfig};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, TicketSource, AIR,
};
use mw_worldgen::dimension::DimensionId;
use std::sync::Arc;

const CRUSHER_POS: BlockPos = BlockPos::new(2, 1, 1);
const GEN_POS: BlockPos = BlockPos::new(0, 1, 1);
const TOP: u8 = 2;

const CIRCUIT_LINE: [(&str, BlockPos); 12] = [
    ("base:generator", GEN_POS),
    ("base:cable", BlockPos::new(1, 1, 1)),
    ("base:signal_inverter:west", BlockPos::new(5, 2, 1)),
    ("base:signal_delay_8:west", BlockPos::new(6, 2, 1)),
    ("base:signal_wire", BlockPos::new(7, 2, 1)),
    ("base:signal_wire", BlockPos::new(7, 2, 2)),
    ("base:signal_wire", BlockPos::new(6, 2, 2)),
    ("base:signal_wire", BlockPos::new(5, 2, 2)),
    ("base:signal_wire", BlockPos::new(4, 2, 2)),
    ("base:signal_wire", BlockPos::new(4, 2, 1)),
    ("base:signal_wire", BlockPos::new(3, 2, 1)),
    ("base:signal_wire", BlockPos::new(2, 2, 1)),
];

fn factory_plan() -> PackPlan {
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect();
    PackPlan { ordered }
}

fn factory_registry(plan: &PackPlan) -> Registry {
    let mut reg = Registry::new();
    let packs = mw_packs::builtin();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(plan, stage, &mut reg).unwrap();
    }
    mw_circuit::register_blocks(&mut reg).unwrap();
    mw_sandbox::hopper::register_hopper_blocks(&mut reg).unwrap();
    reg
}

fn build_factory_world(reg: &Registry) -> mw_runtime::World {
    let mut chunk = Chunk::filled(AIR);
    chunk.set(CRUSHER_POS.local(), reg.lookup("base:crusher").unwrap());
    for (name, at) in CIRCUIT_LINE {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        NameTable::from_registry(reg),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    set.build(WorldConfig {
        tick_ms: 50,
        threads: 1,
        ..Default::default()
    })
    .unwrap()
}

fn arm_factory(st: &mut AuthorityState, reg: &Registry, plan: &PackPlan) {
    let block_names: Vec<String> = (0..reg.len())
        .map(|i| reg.def(BlockId(i as u32)).unwrap().name.clone())
        .collect();
    let (items, recipes) = pack_wire::build(plan).unwrap();
    let factory = FactoryHost::open(reg, items, &recipes, 1, None, 0).unwrap();
    st.dim.circuit = CircuitHost::open(&mut MemoryStore::default(), &block_names).unwrap();
    st.dim.factory = Some(factory);
    st.dim.chunk_revs.insert([0, 0, 0], 1);
    let cable = reg.lookup("base:cable").unwrap();
    assert!(st.land_block_edits(vec![(BlockPos::new(15, 15, 15), cable)]));
    refresh_publications(st).unwrap();
    st.sync_factory().unwrap();
    let industry = &mut st.dim.factory.as_mut().unwrap().state_mut().industry;
    assert_eq!(industry.add_fuel(GEN_POS, "coal", 4), 4);
    let ore = industry.items().id("copper_ore").unwrap().0;
    industry.with_machine(CRUSHER_POS, |m| m.input.insert(ore, 60));
    let spec = cover_item(TOP, Some(&CoverWant::Switch(1)));
    industry.configure(CRUSHER_POS, &spec).unwrap();
}

#[test]
fn extra_dim_tick_advances_space_fall_on_attached_deck() {
    let mut st = build_host();
    let other_st = build_host();
    let other = DimensionId::parse("base:other").unwrap();
    other_st.dim.space_drops.set_dim(other.as_str());
    let other_field = other_st.dim.drop_field;
    let other_space = other_st.dim.space_drops;
    st.add_extra_dim_for_test(other.clone(), other_st.dim.world, Default::default());

    let start = BlockPos::new(coord(20), 5, coord(10));
    let key = st
        .in_dim(&other, |st| {
            st.dim.drop_field = other_field;
            st.dim.space_drops = other_space;
            let blocks = st.deck_blocks().unwrap();
            let key = add_vacuum_ring(st, [0.0, 200.0, 0.0], 12.0);
            st.dim
                .decks
                .set_on_ring(key, start, SAND, &*blocks)
                .unwrap();
            assert_eq!(space_block(st, key, start), Some(SAND));
            key
        })
        .unwrap();

    for _ in 0..60 {
        tick(&mut st).unwrap();
    }

    assert!(st.dim.decks.is_empty(), "主维度附着空间应保持隔离");
    st.in_dim(&other, |st| {
        assert_eq!(
            space_block(st, key, start),
            Some(AIR),
            "额外维度悬空沙块应经统一 tick 开始下落"
        );
        find_sand_u(st, key, coord(10)).expect("额外维度沙块应落定在旋转真空环甲板上");
    })
    .unwrap();
}

#[test]
fn main_and_extra_dim_advance_factory_consistently_via_tick() {
    let plan = factory_plan();
    let reg = factory_registry(&plan);
    let names = Arc::new(NameTable::from_registry(&reg));
    let items = Arc::new(NameTable::from_names(vec!["base:copper_ore".to_owned()]));
    let mut st = AuthorityState::for_test(
        build_factory_world(&reg),
        names,
        items,
        Default::default(),
        Default::default(),
    );
    arm_factory(&mut st, &reg, &plan);

    let deep = DimensionId::parse("base:nether").unwrap();
    st.add_extra_dim_for_test(deep.clone(), build_factory_world(&reg), Default::default());
    st.in_dim(&deep, |st| arm_factory(st, &reg, &plan)).unwrap();

    while st.dim.world.now_ms() < 12_000 {
        tick(&mut st).unwrap();
    }

    let read = |st: &mut AuthorityState| {
        let industry = &mut st.dim.factory.as_mut().unwrap().state_mut().industry;
        industry.with_machine(CRUSHER_POS, |m| m.capture()).unwrap()
    };
    let active = read(&mut st);
    let parked = st.in_dim(&deep, read).unwrap();
    assert_eq!(active.output[0].count, 3, "{active:?}");
    assert_eq!(active, parked);
}

#[test]
fn dimension_state_swap_isolates_per_dim_fields() {
    let mut st = build_host();
    let mut other_st = build_host();
    other_st.dim.world.step().unwrap();
    let other = DimensionId::parse("base:other").unwrap();
    st.add_extra_dim_for_test(other.clone(), other_st.dim.world, Default::default());

    let main_chunk = ChunkPos::new(1, 0, 1);
    let other_chunk = ChunkPos::new(5, 0, 5);
    st.dim.dirty_chunks.insert(main_chunk);
    st.dim.chunk_revs.insert([1, 0, 1], 7);
    let now_main = st.dim.world.now_ms();
    st.dim
        .load_tickets
        .add(TicketSource::Command, 1, main_chunk, 0, 0, None, now_main)
        .unwrap();
    st.in_dim(&other, |st| {
        st.dim.dirty_chunks.insert(other_chunk);
        st.dim.chunk_revs.insert([5, 0, 5], 19);
        let now_other = st.dim.world.now_ms();
        st.dim
            .load_tickets
            .add(TicketSource::Command, 2, other_chunk, 0, 0, None, now_other)
            .unwrap();
    })
    .unwrap();

    let main_t0 = st.dim.world.now_ms();
    let other_t0 = st.in_dim(&other, |st| st.dim.world.now_ms()).unwrap();
    assert_eq!(other_t0, main_t0 + 50);

    tick(&mut st).unwrap();

    assert_eq!(st.dim.world.now_ms(), main_t0 + 50);
    assert!(st.dim.dirty_chunks.contains(&main_chunk));
    assert!(!st.dim.dirty_chunks.contains(&other_chunk));
    assert_eq!(st.dim.chunk_revs.get(&[1, 0, 1]).copied(), Some(7));
    assert_eq!(st.dim.chunk_revs.get(&[5, 0, 5]), None);
    assert!(st.dim.load_tickets.is_protected(main_chunk));
    assert!(!st.dim.load_tickets.is_protected(other_chunk));

    st.in_dim(&other, |st| {
        assert_eq!(st.dim.world.now_ms(), other_t0 + 50);
        assert!(st.dim.dirty_chunks.contains(&other_chunk));
        assert!(!st.dim.dirty_chunks.contains(&main_chunk));
        assert_eq!(st.dim.chunk_revs.get(&[5, 0, 5]).copied(), Some(19));
        assert_eq!(st.dim.chunk_revs.get(&[1, 0, 1]), None);
        assert!(st.dim.load_tickets.is_protected(other_chunk));
        assert!(!st.dim.load_tickets.is_protected(main_chunk));
    })
    .unwrap();
}

#[test]
fn dormant_extra_dim_advances_clock_and_wakes_on_activity() {
    let mut st = build_host();
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(names, Default::default()));
    let empty_world = modules.build(WorldConfig::default()).unwrap();
    let tick_ms = u64::from(empty_world.tick_ms());
    let dormant = DimensionId::parse("base:dormant").unwrap();
    st.add_extra_dim_for_test(dormant.clone(), empty_world, Default::default());

    let t0 = st.in_dim(&dormant, |s| s.dim.world.now_ms()).unwrap();
    tick(&mut st).unwrap();
    let t1 = st.in_dim(&dormant, |s| s.dim.world.now_ms()).unwrap();
    assert_eq!(t1, t0 + tick_ms, "休眠额外维度仍应推进世界时钟");

    let far = ChunkPos::new(9, 0, 9);
    st.in_dim(&dormant, |s| {
        s.dim
            .load_tickets
            .add(TicketSource::Internal, 7, far, 0, 0, Some(t1 + tick_ms), t1)
            .unwrap();
    })
    .unwrap();
    tick(&mut st).unwrap();
    assert!(
        st.in_dim(&dormant, |s| s.dim.load_tickets.is_protected(far))
            .unwrap(),
        "未到期票据应唤醒维度并保持有效"
    );
    tick(&mut st).unwrap();
    assert!(
        !st.in_dim(&dormant, |s| s.dim.load_tickets.is_protected(far))
            .unwrap(),
        "到期票据应在唤醒后的额外维度按期清理"
    );
}
