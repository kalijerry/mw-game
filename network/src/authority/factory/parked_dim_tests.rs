//! 信号电路开关机器：主维度和另一个没有玩家的维度，同一时刻的机器完全相同。
//! 结果与推进步长无关见 `crates/mw-factory-host/tests/circuit_links.rs`。

use super::domain_tests::{host_state_with, plan, registry, POS};
use super::FactoryHost;
use crate::authority::circuit::CircuitHost;
use crate::authority::dim_route::tick_extra;
use crate::authority::pack_wire;
use crate::authority::state::{refresh_publications, AuthorityState};
use crate::authority::terrain::TerrainModule;
use mw_factory_host::{cover_item, CoverWant};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use mw_worldgen::dimension::DimensionId;

const GEN: BlockPos = BlockPos::new(0, 1, 1);
const TOP: u8 = 2;

/// 反相器和 8 步延时首尾相接，约 0.9 秒一个来回，经线接到粉碎机顶上的开关件。
const LINE: [(&str, BlockPos); 12] = [
    ("base:generator", GEN),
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

fn names() -> Vec<String> {
    let reg = registry();
    let name = |i| reg.def(mw_world::BlockId(i as u32)).unwrap().name.clone();
    (0..reg.len()).map(name).collect()
}

fn factory() -> FactoryHost {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory")
}

/// 给当前维度装上电路、工厂、燃料、矿和开关件。
fn arm(st: &mut AuthorityState) {
    st.circuit = CircuitHost::open(&mut MemoryStore::default(), &names()).unwrap();
    st.factory = Some(factory());
    st.chunk_revs.insert([0, 0, 0], 1);
    // 改一格再发布一次：区块登记为常驻。
    let cable = registry().lookup("base:cable").unwrap();
    assert!(st.land_block_edits(vec![(BlockPos::new(15, 15, 15), cable)]));
    refresh_publications(st).unwrap();
    st.sync_factory().unwrap();
    let industry = &mut st.factory.as_mut().unwrap().state_mut().industry;
    assert_eq!(industry.add_fuel(GEN, "coal", 4), 4);
    let ore = industry.items().id("copper_ore").unwrap().0;
    industry.with_machine(POS, |m| m.input.insert(ore, 60));
    let spec = cover_item(TOP, Some(&CoverWant::Switch(1)));
    industry.configure(POS, &spec).unwrap();
}

#[test]
fn a_clock_switches_machines_the_same_with_or_without_a_player() {
    let reg = registry();
    let mut st = host_state_with(Some(factory()), &LINE);
    arm(&mut st);

    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:crusher").unwrap());
    for (name, at) in LINE {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        NameTable::from_registry(&reg),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let deep = DimensionId::parse("base:nether").unwrap();
    let world = set.build(WorldConfig::default()).unwrap();
    st.add_extra_dim_for_test(deep.clone(), world, Default::default());
    st.in_dim(&deep, arm).unwrap();

    while st.world.now_ms() < 12_000 {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
        st.step_factory().unwrap();
        tick_extra(&mut st).unwrap();
    }
    let read = |st: &mut AuthorityState| {
        let industry = &mut st.factory.as_mut().unwrap().state_mut().industry;
        industry.with_machine(POS, |m| m.capture()).unwrap()
    };
    let active = read(&mut st);
    let parked = st.in_dim(&deep, read).unwrap();
    // 一批 4 秒出 3 粉。一直开着的话 12 秒差不多做完三批，时开时关只够一批。
    assert_eq!(active.output[0].count, 3, "{active:?}");
    assert_eq!(active, parked);
}
