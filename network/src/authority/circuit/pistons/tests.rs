//! 活塞推动上限、不可推动方块、2×2 暗门与粘液/蜂蜜双轨 20 周期集成测试。

use super::PistonHost;
use crate::authority::chests::ChestHost;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_circuit::{register_blocks, register_piston_blocks, Cell, Piece, Switch};
use mw_coord::Coord;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::signal_names::{
    HONEY_BLOCK, MOVING_BLOCK, PISTON_BLOCK, PISTON_HEAD_BLOCK, SLIME_BLOCK, STICKY_PISTON_BLOCK,
};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) fn world_registry() -> (Registry, Arc<NameTable>) {
    let mut reg = Registry::new();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_sandbox::hopper::register_hopper_blocks(&mut reg).unwrap();
    register_blocks(&mut reg).unwrap();
    register_piston_blocks(&mut reg).unwrap();
    reg.register(mw_world::BlockDef::solid("base:obsidian", 1))
        .unwrap();
    let names: Vec<String> = (0..reg.len())
        .map(|i| reg.def(BlockId(i as u32)).unwrap().name.clone())
        .collect();
    (reg, Arc::new(NameTable::from_names(names)))
}

fn id_of(names: &NameTable, name: &str) -> BlockId {
    BlockId(names.names().iter().position(|n| n == name).unwrap() as u32)
}

pub(super) fn host(chunks: BTreeMap<ChunkPos, Chunk>, names: Arc<NameTable>) -> AuthorityState {
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    let world = set.build(WorldConfig::default()).unwrap();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        Arc::new(NameTable::from_names(vec![])),
        Default::default(),
        Default::default(),
    );
    st.chests = ChestHost::new(Arc::new(items)).with_sim(Arc::new(recipes), 0);
    st
}

pub(super) fn base_chunks() -> BTreeMap<ChunkPos, Chunk> {
    let mut map = BTreeMap::new();
    for cx in -1..=2 {
        for cz in -1..=1 {
            map.insert(ChunkPos::new(cx, 0, cz), Chunk::default());
        }
    }
    map
}

fn block_at(st: &AuthorityState, c: Cell) -> BlockId {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let p = BlockPos::new(c[0], c[1], c[2]);
    snap.chunks
        .get(&p.chunk())
        .map_or(AIR, |ch| ch.get(p.local()))
}

pub(super) fn name_at<'a>(st: &AuthorityState, names: &'a NameTable, c: Cell) -> &'a str {
    names.names()[block_at(st, c).0 as usize].as_str()
}

pub(super) fn place(st: &mut AuthorityState, names: &NameTable, pairs: &[(Cell, &str)]) {
    let edits = pairs
        .iter()
        .map(|&(c, n)| (BlockPos::new(c[0], c[1], c[2]), id_of(names, n)))
        .collect();
    assert!(st.land_block_edits(edits));
}

pub(super) fn step(st: &mut AuthorityState, ticks: usize) {
    for _ in 0..ticks {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
    }
}

#[test]
fn push_limit_and_immovable_list_enforced_atomically() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let piston = [0, 5, 0];
    let p_name = format!("{PISTON_BLOCK}:east");
    let mut setup: Vec<(Cell, &str)> = vec![(piston, &p_name)];
    for x in 1..=12 {
        setup.push(([x, 5, 0], "base:cobble"));
    }
    place(&mut st, &names, &setup);
    step(&mut st, 2);
    place(
        &mut st,
        &names,
        &[([-1, 5, 0], &Piece::Switch(Switch::Lever, true).name())],
    );
    step(&mut st, 4);
    assert_eq!(
        name_at(&st, &names, [1, 5, 0]),
        format!("{PISTON_HEAD_BLOCK}:east")
    );
    assert_eq!(name_at(&st, &names, [13, 5, 0]), "base:cobble");

    place(
        &mut st,
        &names,
        &[([-1, 5, 0], &Piece::Switch(Switch::Lever, false).name())],
    );
    step(&mut st, 4);
    assert_eq!(name_at(&st, &names, [1, 5, 0]), "base:air");
    place(&mut st, &names, &[([1, 5, 0], "base:cobble")]);
    step(&mut st, 2);
    place(
        &mut st,
        &names,
        &[([-1, 5, 0], &Piece::Switch(Switch::Lever, true).name())],
    );
    step(&mut st, 4);
    assert_eq!(name_at(&st, &names, [1, 5, 0]), "base:cobble");

    place(
        &mut st,
        &names,
        &[
            ([0, 9, 0], &p_name),
            ([1, 9, 0], "base:obsidian"),
            ([-1, 9, 0], &Piece::Switch(Switch::Lever, true).name()),
            ([0, 12, 0], &p_name),
            ([1, 12, 0], MOVING_BLOCK),
            ([-1, 12, 0], &Piece::Switch(Switch::Lever, true).name()),
        ],
    );
    step(&mut st, 4);
    assert_eq!(name_at(&st, &names, [1, 9, 0]), "base:obsidian");
    assert_eq!(name_at(&st, &names, [1, 12, 0]), MOVING_BLOCK);
}

#[test]
fn hidden_door_2x2_and_parallel_slime_honey_shuttle_20_cycles() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let p_east = format!("{STICKY_PISTON_BLOCK}:east");
    let p_west = format!("{STICKY_PISTON_BLOCK}:west");
    let on = Piece::Switch(Switch::Lever, true).name();
    let off = Piece::Switch(Switch::Lever, false).name();

    for y in [4 as Coord, 5] {
        place(
            &mut st,
            &names,
            &[
                ([0, y, 0], &p_east),
                ([1, y, 0], "base:planks"),
                ([5, y, 0], &p_west),
                ([4, y, 0], "base:planks"),
            ],
        );
    }
    place(
        &mut st,
        &names,
        &[
            ([0, 4, 4], &p_east),
            ([1, 4, 4], SLIME_BLOCK),
            ([2, 4, 4], SLIME_BLOCK),
            ([0, 4, 5], &p_east),
            ([1, 4, 5], HONEY_BLOCK),
        ],
    );
    step(&mut st, 2);

    for _cycle in 0..20 {
        place(
            &mut st,
            &names,
            &[
                ([-1, 4, 0], &on),
                ([-1, 5, 0], &on),
                ([6, 4, 0], &on),
                ([6, 5, 0], &on),
                ([-1, 4, 4], &on),
            ],
        );
        step(&mut st, 3);
        assert_eq!(name_at(&st, &names, [2, 4, 0]), "base:planks");
        assert_eq!(name_at(&st, &names, [3, 5, 0]), "base:planks");
        assert_eq!(name_at(&st, &names, [3, 4, 4]), SLIME_BLOCK);
        assert_eq!(name_at(&st, &names, [1, 4, 5]), HONEY_BLOCK);

        place(
            &mut st,
            &names,
            &[
                ([-1, 4, 0], &off),
                ([-1, 5, 0], &off),
                ([6, 4, 0], &off),
                ([6, 5, 0], &off),
                ([-1, 4, 4], &off),
            ],
        );
        step(&mut st, 3);
        assert_eq!(name_at(&st, &names, [2, 4, 0]), "base:air");
        assert_eq!(name_at(&st, &names, [3, 5, 0]), "base:air");
        assert_eq!(name_at(&st, &names, [1, 4, 4]), SLIME_BLOCK);
        assert_eq!(name_at(&st, &names, [2, 4, 4]), SLIME_BLOCK);
    }

    let mut store = MemoryStore::default();
    PistonHost::default().save(&mut store).unwrap();
    assert!(PistonHost::open(&mut store).unwrap().extended().is_empty());
    mw_save::StateStore::write_state(&mut store, super::rules::PISTON_DOMAIN, &[99]).unwrap();
    assert!(PistonHost::open(&mut store).is_err());
}

#[test]
fn sticky_piston_empty_retracts_when_pull_target_is_extended_piston() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let sticky_east = format!("{STICKY_PISTON_BLOCK}:east");
    let plain_east = format!("{PISTON_BLOCK}:east");
    let head_east = format!("{PISTON_HEAD_BLOCK}:east");
    let on = Piece::Switch(Switch::Lever, true).name();
    let off = Piece::Switch(Switch::Lever, false).name();

    place(
        &mut st,
        &names,
        &[([0, 4, 0], &sticky_east), ([2, 4, 0], &plain_east)],
    );
    step(&mut st, 2);
    place(&mut st, &names, &[([-1, 4, 0], &on), ([2, 5, 0], &on)]);
    step(&mut st, 4);
    assert_eq!(name_at(&st, &names, [1, 4, 0]), head_east);
    assert_eq!(name_at(&st, &names, [3, 4, 0]), head_east);

    // 断电 A 时 B 仍处于伸出态：A 必须空收回，不得卡死在伸出态，且 B 原地不动。
    place(&mut st, &names, &[([-1, 4, 0], &off)]);
    step(&mut st, 4);
    assert_eq!(name_at(&st, &names, [1, 4, 0]), "base:air");
    assert!(!st.circuit.pistons.extended().contains(&[0, 4, 0]));
    assert_eq!(name_at(&st, &names, [2, 4, 0]), plain_east);
    assert_eq!(name_at(&st, &names, [3, 4, 0]), head_east);
    assert!(st.circuit.pistons.extended().contains(&[2, 4, 0]));
}

#[test]
fn non_piston_signal_and_edge_overflow_are_safe() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);
    place(
        &mut st,
        &names,
        &[([0, 4, 0], &Piece::Switch(Switch::Lever, true).name())],
    );
    step(&mut st, 3);
    assert!(st.circuit.pistons.motions().is_empty());

    let max = Coord::MAX;
    assert_eq!(
        super::guards::step_cell_checked([max, 0, 0], [1, 0, 0]),
        None
    );
    assert_eq!(
        super::guards::step_cell_checked([max, 0, 0], [-1, 0, 0]),
        Some([max - 1, 0, 0])
    );
}
