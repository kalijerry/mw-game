//! 铜傀儡测试共享夹具与漏斗吸取世界掉落物集成测试；分拣与三级合成见 `tests_sorter`。

use crate::authority::chests::ChestHost;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_coord::Coord;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_containers::hopper::HOPPER_SLOTS;
use mw_mod_containers::Chest;
use mw_mod_drops::{DropsSnapshot, HostDrops, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) fn test_registry() -> (Registry, Arc<NameTable>) {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg).unwrap();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_sandbox::hopper::register_hopper_blocks(&mut reg).unwrap();
    mw_sandbox::crafter::register_crafter_block(&mut reg).unwrap();
    mw_circuit::register_blocks(&mut reg).unwrap();
    mw_sandbox::copper_golem::register_copper_golem_blocks(&mut reg).unwrap();
    let names: Vec<String> = (0..reg.len())
        .map(|i| reg.def(BlockId(i as u32)).unwrap().name.clone())
        .collect();
    (reg, Arc::new(NameTable::from_names(names)))
}

pub(super) fn test_host(
    names: Arc<NameTable>,
) -> (AuthorityState, Arc<ItemRegistry>, Arc<RecipeRegistry>) {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let (items, recipes) = (Arc::new(items), Arc::new(recipes));
    let mut chunks = BTreeMap::new();
    for cx in -1..=3 {
        for cz in -1..=1 {
            chunks.insert(ChunkPos::new(cx, 0, cz), Chunk::default());
        }
    }
    let item_names: Vec<String> = items.ids().map(|id| items.get(id).key.clone()).collect();
    let drop_field = crate::authority::drop_field::ServerDropField::default();
    drop_field.set_names(names.names().to_vec());
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    set.add(HostDrops::new(true, None).with_field(Arc::new(drop_field.clone())));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(item_names)),
        Default::default(),
        Default::default(),
    );
    st.drop_field = drop_field;
    st.chests = ChestHost::new(items.clone()).with_sim(recipes.clone(), 0);
    (st, items, recipes)
}

pub(super) fn id_of(names: &NameTable, name: &str) -> BlockId {
    BlockId(names.names().iter().position(|n| n == name).unwrap() as u32)
}

pub(super) fn place(st: &mut AuthorityState, names: &NameTable, pairs: &[([Coord; 3], &str)]) {
    let edits = pairs
        .iter()
        .map(|&(p, n)| (BlockPos::new(p[0], p[1], p[2]), id_of(names, n)))
        .collect();
    assert!(st.land_block_edits(edits));
}

pub(super) fn block_name<'a>(st: &AuthorityState, names: &'a NameTable, p: [Coord; 3]) -> &'a str {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let bp = BlockPos::new(p[0], p[1], p[2]);
    let id = snap
        .chunks
        .get(&bp.chunk())
        .map_or(AIR, |c| c.get(bp.local()));
    names.names()[id.0 as usize].as_str()
}

pub(super) fn spawn_drop(
    st: &mut AuthorityState,
    _items: &ItemRegistry,
    pos: [f64; 3],
    key: &str,
    count: u32,
) {
    let rev = st.world.revision(DROPS_ID).unwrap_or(0);
    let idx = st
        .catalog
        .items
        .names()
        .iter()
        .position(|n| n == key)
        .unwrap() as u32;
    let payload =
        crate::authority::exec_throw::spawn_line(st, None, (pos, [0.0; 3]), (idx, count, 0))
            .into_bytes();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 99,
            op: rev + 1,
            expected_revision: rev,
            payload,
        })
        .unwrap();
}

pub(super) fn step(st: &mut AuthorityState, ticks: usize) {
    for _ in 0..ticks {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
        st.step_hoppers().unwrap();
        st.step_copper_golems().unwrap();
    }
}

pub(super) fn chest_total(st: &AuthorityState, pos: [Coord; 3], item: &str) -> u32 {
    let items = st.chests.items();
    let id = items.id(item).unwrap().0;
    st.chests.containers.get(pos).map_or(0, |c| c.count_of(id))
}

#[test]
fn hopper_sucks_world_drops_respects_signal_lock_and_solid_cover() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let h_open: [Coord; 3] = [0, 2, 0];
    let h_locked: [Coord; 3] = [3, 2, 0];
    let h_covered: [Coord; 3] = [6, 2, 0];
    place(
        &mut st,
        &names,
        &[
            (h_open, "base:hopper_floor"),
            (h_locked, "base:hopper_floor"),
            ([4, 2, 0], "base:lever_on"),
            (h_covered, "base:hopper_floor"),
            ([6, 3, 0], "base:stone"),
        ],
    );
    for p in [h_open, h_locked, h_covered] {
        st.chests
            .containers
            .insert(p, Chest::new(HOPPER_SLOTS, items.clone()));
    }
    spawn_drop(&mut st, &items, [0.5, 3.2, 0.5], "iron_ingot", 5);
    spawn_drop(&mut st, &items, [3.5, 3.2, 0.5], "iron_ingot", 5);
    spawn_drop(&mut st, &items, [6.5, 4.2, 0.5], "iron_ingot", 5);

    step(&mut st, 12);
    assert_eq!(
        chest_total(&st, h_open, "iron_ingot"),
        5,
        "空地上漏斗应吸走 5 个掉落物"
    );
    assert_eq!(
        chest_total(&st, h_locked, "iron_ingot"),
        0,
        "信号锁定漏斗不得吸物"
    );
    assert_eq!(
        chest_total(&st, h_covered, "iron_ingot"),
        0,
        "整格实心方块阻挡漏斗吸物"
    );
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let remaining: u32 = snap.drops.iter().map(|d| d.count).sum();
    assert_eq!(remaining, 10, "总件数守恒（吸走 5，地面剩 10）");
}
