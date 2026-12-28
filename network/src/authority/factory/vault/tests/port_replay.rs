//! 流体与物品导入导出口的崩溃后重放专门测试：日志重放只执行一次，中途存盘重开数量守恒。

use super::*;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_mod_containers::{Chest, Containers};
mod break_ports;
mod fluid_and_item_ports_replay_from_journal_exactly_once_ops;
mod speed_cards;

const RACK: [Coord; 3] = [1, 1, 1];
const LINE_A: [Coord; 3] = [2, 1, 1];
const LINE_B: [Coord; 3] = [3, 1, 1];
const IN: [Coord; 3] = [2, 2, 1];
const OUT: [Coord; 3] = [3, 2, 1];
const SOURCE: [Coord; 3] = [2, 3, 1];
const TARGET: [Coord; 3] = [3, 3, 1];
const FROM: [Coord; 3] = [2, 2, 2];
const INTO: [Coord; 3] = [3, 2, 2];
const TERM_POS: [Coord; 3] = [4, 1, 1];

fn registry() -> (PackPlan, Registry) {
    let plan = plan();
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    (plan, reg)
}

fn build_port_server(
    store_dir: &std::path::Path,
    fresh: bool,
    initial_planks: u32,
    initial_fluid: u32,
) -> (AuthorityState, TerrainSnapshot, u32) {
    let (plan, reg) = registry();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let mut store = if fresh {
        DirStore::create(store_dir, &reg, Default::default()).unwrap()
    } else {
        DirStore::open(store_dir, &reg).unwrap()
    };
    let at = |p: [Coord; 3]| BlockPos::new(p[0], p[1], p[2]);
    let blocks = [
        (RACK, "base:vault_rack"),
        (LINE_A, "base:vault_line_light"),
        (LINE_B, "base:vault_line_light"),
        (TERM_POS, "base:vault_term"),
        (IN, "base:vault_port_in"),
        (OUT, "base:vault_port_out"),
        (SOURCE, "base:tank"),
        (TARGET, "base:tank"),
        (FROM, "base:chest"),
        (INTO, "base:chest"),
    ];
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in blocks {
        let id = reg.lookup(name).unwrap();
        world.set_block(at(p), id);
        chunk.set(at(p).local(), id);
    }
    if fresh {
        let mut before = VaultNet::new(&reg);
        let events = world.drain_events();
        before.apply(&world, &events, &events);
        for name in ["vault_disk_1", "vault_disk_fluid_1"] {
            let disk = mw_vault_host::disk_for(name).unwrap();
            let stack = disk_stack(&items, &disk).unwrap();
            assert_eq!(
                before.use_rack(at(RACK), Some(stack), &items),
                RackUse::Inserted
            );
        }
        assert!(before.save_state(&mut store, &items).is_empty());
    }
    let names = Arc::new(NameTable::from_names(
        (0..reg.len() as u32)
            .map(|i| reg.def(mw_world::BlockId(i)).unwrap().name.clone())
            .collect(),
    ));
    let mut set = ModuleSet::new();
    set.add(crate::authority::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk.clone())].into(),
    ));
    // 掉落域和掉落要用的物品表：拆方块的测试要看地上掉了什么。
    pack_wire::add_drops(&mut set, Some(&plan), &names, None);
    let dropped = "base:plank,vault_card_speed,vault_port_in,vault_port_out,vault_rack";
    let dropped = NameTable::from_names(dropped.split(',').map(String::from).collect());
    let rt_world = set.build(WorldConfig::default()).unwrap();
    let published = crew::resident(&rt_world, &names);
    let mut st = AuthorityState::for_test(
        rt_world,
        names,
        Arc::new(dropped),
        published,
        Default::default(),
    );
    let mut memory = mw_runtime::MemoryStore::default();
    let (specs, seed) = (&st.catalog.block_names, (1, 0));
    st.catalog.block_table = pack_wire::open(&plan, &mut memory, &items, (specs, &reg), seed.0, 0)
        .unwrap()
        .1;
    st.factory = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store).unwrap();
    st.players = Players::new(Arc::new(items.fresh()), Arc::new(recipes));
    st.players.admit(ME, None, [3.5, 2.0, 0.5], 0);
    st.chests = crate::authority::chests::ChestHost::new(Arc::new(items));
    for p in [FROM, INTO] {
        let empty = Chest::from_slots(vec![None; 27], st.chests.items().clone());
        st.chests.containers.insert(p, empty);
    }
    if initial_planks > 0 {
        let plank = st.chests.items().id("plank").unwrap();
        let mut slots = vec![None; 27];
        slots[0] = Some(mw_items::ItemStack::new(plank, initial_planks));
        st.chests.containers.set_slots(FROM, slots);
    }
    st.sync_factory().unwrap();
    let fluid = (0..256)
        .find(|&k| {
            st.factory
                .as_ref()
                .unwrap()
                .state
                .industry
                .fluid_key(k)
                .is_some()
        })
        .expect("登记过的液体");
    if initial_fluid > 0 {
        let host = st.factory.as_mut().unwrap();
        let src = host.state.tanks.tank_at(&host.mirror, at(SOURCE)).unwrap();
        src.write().unwrap().fill(fluid, initial_fluid).unwrap();
    }
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1
        .clone();
    (st, snap, fluid)
}

fn chest_count(chests: &Containers, pos: [Coord; 3]) -> u32 {
    chests
        .get(pos)
        .map_or(0, |c| c.slots().iter().flatten().map(|s| s.count).sum())
}

fn port_state(st: &mut AuthorityState) -> (String, String) {
    match st
        .factory
        .as_mut()
        .unwrap()
        .vault_view(OUT, None)
        .unwrap()
        .page
    {
        Some(RemotePage::Port { fluid, items, .. }) => (fluid, items.concat()),
        other => panic!("{other:?}"),
    }
}

fn target_contents(st: &mut AuthorityState) -> Option<(u32, u32)> {
    let h = st.factory.as_mut().unwrap();
    let p = BlockPos::new(TARGET[0], TARGET[1], TARGET[2]);
    let tank = h.state.tanks.tank_at(&h.mirror, p).unwrap();
    let out = tank.read().unwrap().contents();
    out
}

fn run_beats(
    st: &mut AuthorityState,
    snap: &TerrainSnapshot,
    revs: &BTreeMap<[Coord; 3], u64>,
    now: &mut u64,
    beats: usize,
) {
    for _ in 0..beats {
        *now += 500;
        let h = st.dim.factory.as_mut().unwrap();
        h.step_chests(snap, revs, *now, &mut st.dim.chests.containers)
            .unwrap();
    }
}

fn net_totals(st: &mut AuthorityState) -> (u64, u64) {
    let view = st
        .factory
        .as_mut()
        .unwrap()
        .vault_view(TERM_POS, None)
        .unwrap();
    let fluid = view.lines.iter().filter(|l| l.fluid).map(|l| l.count).sum();
    let items = view
        .lines
        .iter()
        .filter(|l| !l.fluid)
        .map(|l| l.count)
        .sum();
    (fluid, items)
}

fn save_checkpoint(dir: &std::path::Path, st: &mut AuthorityState) {
    let (_, reg) = registry();
    let mut store = DirStore::open(dir, &reg).unwrap();
    st.factory.as_mut().unwrap().save(&mut store).unwrap();
}
