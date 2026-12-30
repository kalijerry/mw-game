//! 活塞推动侦测器极简飞行器时钟、甘蔗催熟侦测收割与发射器搬移游标持久化测试。

use super::super::pistons::PistonHost;
use super::super::CircuitHost;
use crate::authority::chests::ChestHost;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_coord::Coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::dispenser::EMITTER_SLOTS;
use mw_mod_containers::Chest;
use mw_mod_drops::DropsModule;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) fn full_host() -> (AuthorityState, Arc<ItemRegistry>) {
    let reg = crate::authority::block_table::build_reference().unwrap();
    let names: Vec<String> = (0..reg.len())
        .map(|i| {
            mw_world::BlockRegistry::def(&reg, BlockId(i as u32))
                .unwrap()
                .name
                .clone()
        })
        .collect();
    let names = Arc::new(NameTable::from_names(names));
    let mut chunks = BTreeMap::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            chunks.insert(ChunkPos::new(cx, 0, cz), Chunk::default());
        }
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    set.add(DropsModule);
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(items);
    let item_names = Arc::new(NameTable::from_names(
        items.ids().map(|id| items.get(id).key.clone()).collect(),
    ));
    let mut st = AuthorityState::for_test(
        world,
        names,
        item_names,
        Default::default(),
        Default::default(),
    );
    st.catalog.explicit_items = true;
    st.chests = ChestHost::new(items.clone()).with_sim(Arc::new(recipes), 0);
    st.grants
        .grant(
            crate::authority::hash_ticket(&[1; 32]),
            mw_session::PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.grants
        .set_blast_access(crate::authority::policy::BlastAccess::Everyone);
    (st, items)
}

pub(super) fn set_blocks(st: &mut AuthorityState, list: &[([Coord; 3], &str)]) {
    let edits = list
        .iter()
        .map(|&([x, y, z], name)| {
            let idx = st
                .catalog
                .block_names
                .iter()
                .position(|n| n == name)
                .unwrap_or_else(|| panic!("missing block {name}"));
            (BlockPos::new(x, y, z), BlockId(idx as u32))
        })
        .collect();
    assert!(st.land_block_edits(edits));
}

pub(super) fn block_at(st: &AuthorityState, [x, y, z]: [Coord; 3]) -> String {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let p = BlockPos::new(x, y, z);
    st.catalog.block_names[snap.chunks[&p.chunk()].get(p.local()).0 as usize].clone()
}

pub(super) fn step(st: &mut AuthorityState, ticks: usize) {
    for _ in 0..ticks {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
        st.step_emitters().unwrap();
    }
}

pub(super) fn put_dispenser(
    st: &mut AuthorityState,
    reg: &Arc<ItemRegistry>,
    pos: [Coord; 3],
    block: &str,
    slots: &[(usize, ItemStack)],
) {
    set_blocks(st, &[(pos, block)]);
    let mut raw = vec![None; EMITTER_SLOTS];
    for &(i, stack) in slots {
        raw[i] = Some(stack);
    }
    st.chests
        .containers
        .insert(pos, Chest::from_slots(raw, reg.clone()));
}

#[test]
fn piston_pushes_observer_to_start_clock_reloads_and_pulls_to_stop() {
    let (mut st, _) = full_host();
    step(&mut st, 1);

    set_blocks(
        &mut st,
        &[
            ([5, 5, 5], "base:observer:east"),
            ([4, 5, 5], "base:signal_wire"),
            ([7, 5, 5], "base:observer:west"),
            ([8, 5, 5], "base:sticky_piston:west"),
            ([9, 5, 5], "base:lever"),
        ],
    );
    step(&mut st, 2);
    assert_eq!(st.circuit.level([4, 5, 5]), 0);

    // 推入 B 与 A 面对面组成稳定脉冲时钟。
    set_blocks(&mut st, &[([9, 5, 5], "base:lever_on")]);
    step(&mut st, 2);
    assert_eq!(block_at(&st, [6, 5, 5]), "base:observer:west");
    let mut levels = Vec::new();
    for _ in 0..6 {
        step(&mut st, 1);
        levels.push(st.circuit.level([4, 5, 5]));
    }
    assert!(
        levels == vec![15, 0, 15, 0, 15, 0] || levels == vec![0, 15, 0, 15, 0, 15],
        "unexpected clock levels: {levels:?}"
    );

    // 中途持久化并恢复侦测器与活塞伸出状态，验证时钟可继续运转。
    let mut store = MemoryStore::default();
    st.circuit.save(&mut store).unwrap();
    let reopened = CircuitHost::open(&mut store, &st.catalog.block_names).unwrap();
    assert!(reopened.pistons.extended().contains(&[8, 5, 5]));
    assert!(reopened.site().watches_cell([6, 5, 5]));
    assert!(PistonHost::open(&mut store)
        .unwrap()
        .extended()
        .contains(&[8, 5, 5]));

    // 断电收回 B，时钟停止。
    set_blocks(&mut st, &[([9, 5, 5], "base:lever")]);
    step(&mut st, 5);
    assert_eq!(block_at(&st, [7, 5, 5]), "base:observer:west");
    assert_eq!(st.circuit.level([4, 5, 5]), 0);
}

#[test]
fn sugar_cane_bonemeal_growth_triggers_observer_and_piston_harvest() {
    let (mut st, reg) = full_host();
    step(&mut st, 1);

    let cane = [5, 4, 5];
    let cane_top = [5, 5, 5];
    let meal = ItemStack::new(reg.id("bone_meal").unwrap(), 1);
    put_dispenser(
        &mut st,
        &reg,
        [5, 4, 4],
        "base:dispenser:south",
        &[(0, meal)],
    );
    set_blocks(
        &mut st,
        &[
            ([5, 3, 5], "base:sand"),
            ([6, 3, 5], "base:water"),
            (cane, "base:crop_cane_s1"),
            ([5, 4, 3], "base:lever"),
            ([6, 5, 5], "base:observer:west"),
            ([7, 5, 5], "base:signal_wire"),
            ([7, 5, 6], "base:signal_wire"),
            ([6, 5, 6], "base:signal_wire"),
            ([5, 5, 6], "base:signal_wire"),
            ([4, 5, 6], "base:signal_wire"),
            ([3, 5, 6], "base:signal_wire"),
            ([3, 5, 5], "base:signal_wire"),
            ([4, 5, 5], "base:piston:east"),
        ],
    );
    step(&mut st, 2);
    assert_eq!(block_at(&st, cane_top), "base:air");

    // 发射器施骨粉让甘蔗长到 [5,5,5]，侦测器感知并驱动活塞推出收割上段。
    set_blocks(&mut st, &[([5, 4, 3], "base:lever_on")]);
    let mut saw_harvest = false;
    for _ in 0..8 {
        step(&mut st, 1);
        if block_at(&st, cane_top) == "base:piston_head:east" {
            saw_harvest = true;
            break;
        }
    }
    assert!(saw_harvest, "expected piston to harvest grown cane segment");
    assert_eq!(block_at(&st, cane), "base:crop_cane_s1");
    assert_eq!(
        st.chests.containers.get([5, 4, 4]).unwrap().slots()[0].map_or(0, |s| s.count),
        0
    );
}

#[test]
fn piston_moving_dispenser_preserves_contents_and_round_robin_cursor() {
    let (mut st, reg) = full_host();
    step(&mut st, 1);

    let cobble = ItemStack::new(reg.id("cobble").unwrap(), 1);
    put_dispenser(
        &mut st,
        &reg,
        [2, 5, 5],
        "base:dispenser:up",
        &[(0, cobble), (1, cobble)],
    );
    set_blocks(
        &mut st,
        &[
            ([2, 5, 4], "base:lever"),
            ([1, 5, 5], "base:piston:east"),
            ([0, 5, 5], "base:lever"),
        ],
    );
    step(&mut st, 2);

    // 第一次触发：发射槽位 0，游标推进到 1。
    set_blocks(&mut st, &[([2, 5, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(st.circuit.site().emitter_next_slot([2, 5, 5]), 1);
    assert_eq!(
        st.chests.containers.get([2, 5, 5]).unwrap().slots()[0].map_or(0, |s| s.count),
        0
    );
    assert_eq!(
        st.chests.containers.get([2, 5, 5]).unwrap().slots()[1].map_or(0, |s| s.count),
        1
    );

    // 活塞将发射器向东推到 [3, 5, 5]，内容与游标必须完整跟随。
    set_blocks(&mut st, &[([0, 5, 5], "base:lever_on")]);
    step(&mut st, 3);
    assert_eq!(block_at(&st, [3, 5, 5]), "base:dispenser:up");
    assert_eq!(st.circuit.site().emitter_next_slot([3, 5, 5]), 1);
    assert_eq!(st.circuit.site().emitter_next_slot([2, 5, 5]), 0);
    assert_eq!(
        st.chests.containers.get([3, 5, 5]).unwrap().slots()[1].map_or(0, |s| s.count),
        1
    );

    let mut store = MemoryStore::default();
    st.circuit.save(&mut store).unwrap();
    let reopened = CircuitHost::open(&mut store, &st.catalog.block_names).unwrap();
    assert_eq!(reopened.site().emitter_next_slot([3, 5, 5]), 1);
}
