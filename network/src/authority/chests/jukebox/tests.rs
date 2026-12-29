//! 唱片机服务端权威测试：插拔守恒、比较器 1–15 输出、上方箱体 3 盘无缝轮播与存读档重开。

use super::*;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TERRAIN_ID};
use mw_items::ItemStack;
use mw_mod_containers::jukebox::{disc_duration_ms, DISCS, JUKEBOX_BLOCK};
use mw_mod_containers::Chest;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, NameTable, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn world_with_jukebox(
    above_block: &str,
) -> (AuthorityState, [Coord; 3], [Coord; 3], Arc<ItemRegistry>) {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg).unwrap();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_circuit::register_blocks(&mut reg).unwrap();
    mw_sandbox::jukebox::register_jukebox_block(&mut reg).unwrap();
    if above_block == "base:chest_copper" {
        reg.register(mw_world::BlockDef::solid("base:chest_copper", 1))
            .unwrap();
    }
    let jb_id = reg.lookup(JUKEBOX_BLOCK).unwrap();
    let up_id = reg.lookup(above_block).unwrap();
    let cmp_id = reg.lookup("base:signal_compare").unwrap();
    let names = Arc::new(NameTable::from_registry(&reg));
    let items_arc = Arc::new(mw_sandbox::builtin().unwrap().0);
    let mut chunk = Chunk::filled(AIR);
    let (jb, up, cmp) = ([2, 1, 2], [2, 2, 2], [2, 1, 3]);
    chunk.set(LocalPos::new(jb[0] as u8, jb[1] as u8, jb[2] as u8), jb_id);
    chunk.set(LocalPos::new(up[0] as u8, up[1] as u8, up[2] as u8), up_id);
    chunk.set(
        LocalPos::new(cmp[0] as u8, cmp[1] as u8, cmp[2] as u8),
        cmp_id,
    );
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 0, 0), chunk);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    let world = set
        .build(WorldConfig {
            tick_ms: 1000,
            ..Default::default()
        })
        .unwrap();
    let item_names = Arc::new(NameTable::from_names(
        items_arc
            .ids()
            .map(|id| items_arc.get(id).key.clone())
            .collect(),
    ));
    let st = AuthorityState::for_test(
        world,
        names,
        item_names,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    (st, jb, up, items_arc)
}

fn total_discs(st: &AuthorityState, jb: [Coord; 3], up: [Coord; 3], player: PlayerId) -> usize {
    let items = st.chests.items();
    let count_slots = |pos| {
        st.chests
            .containers
            .get(pos)
            .map_or(0, |c| c.slots().iter().flatten().count())
    };
    let bag = st.players.state.core(player.0).map_or(0, |c| {
        (0..c.active().inv.len())
            .filter_map(|i| c.active().inv.get(i))
            .filter(|s| mw_mod_containers::jukebox::is_music_disc(&items.get(s.item).key))
            .count()
    });
    count_slots(jb) + count_slots(up) + bag
}

fn settle_circuit(st: &mut AuthorityState) {
    st.step_circuit().unwrap();
    st.world.step().unwrap();
    st.step_circuit().unwrap();
}

#[test]
fn three_disc_copper_chest_playlist_loops_emits_signal_and_survives_restart() {
    let (mut st, jb, up, items) = world_with_jukebox("base:chest_copper");
    let d1 = ItemStack::new(items.id(DISCS[0].key).unwrap(), 1);
    let d2 = ItemStack::new(items.id(DISCS[6].key).unwrap(), 1);
    let d3 = ItemStack::new(items.id(DISCS[14].key).unwrap(), 1);
    let mut chest = Chest::new(36, items.clone());
    chest.set_slot(0, Some(d1));
    chest.set_slot(1, Some(d2));
    chest.set_slot(2, Some(d3));
    st.chests
        .containers
        .insert(jb, Chest::new(1, items.clone()));
    st.chests.containers.insert(up, chest);

    // 首次推进自动从铜箱拉出第 1 张唱片并输出信号 1。
    st.step_jukeboxes().unwrap();
    settle_circuit(&mut st);
    assert_eq!(st.chests.jukebox.records[&jb].track, 1);
    assert_eq!(st.chests.jukebox.records[&jb].next_track, 7);
    assert_eq!(total_discs(&st, jb, up, PlayerId(1)), 3);
    assert_eq!(st.jukebox_spectacles().len(), 1);
    assert_eq!(st.circuit.level([2, 1, 3]), 1, "比较器应读到唱片信号 1");

    // 推进到第 1 首结束：归还原槽 0，切到第 2 首（信号 7）。
    let due1 = st.chests.jukebox.records[&jb].start_ms + u64::from(disc_duration_ms(1).unwrap());
    while st.world.now_ms() < due1 {
        st.world.step().unwrap();
    }
    st.step_jukeboxes().unwrap();
    settle_circuit(&mut st);
    assert_eq!(st.chests.jukebox.records[&jb].track, 7);
    assert_eq!(st.chests.jukebox.records[&jb].next_track, 15);
    assert_eq!(st.chests.containers.get(up).unwrap().slots()[0], Some(d1));
    assert_eq!(st.chests.containers.get(up).unwrap().slots()[1], None);
    assert_eq!(total_discs(&st, jb, up, PlayerId(1)), 3);
    assert_eq!(st.circuit.level([2, 1, 3]), 7, "比较器应读到唱片信号 7");

    // 模拟中途存盘并重启加载：唱片机与箱内唱片均不丢失。
    let mut store = MemoryStore::default();
    st.chests.stage_save(&mut store).unwrap();
    let reloaded = ChestHost::load(&mut store, items.clone()).unwrap();
    assert_eq!(reloaded.jukebox.records[&jb].track, 7);
    assert_eq!(reloaded.jukebox.records[&jb].source_slot, 1);
    assert_eq!(reloaded.containers.get(jb).unwrap().slots()[0], Some(d2));
    assert_eq!(reloaded.containers.get(up).unwrap().slots()[0], Some(d1));
    assert_eq!(reloaded.containers.get(up).unwrap().slots()[2], Some(d3));

    // 播完第 2 首 -> 切第 3 首（信号 15），再播完第 3 首 -> 回绕第 1 首（信号 1）。
    let due2 = st.chests.jukebox.records[&jb].start_ms + u64::from(disc_duration_ms(7).unwrap());
    while st.world.now_ms() < due2 {
        st.world.step().unwrap();
    }
    st.step_jukeboxes().unwrap();
    settle_circuit(&mut st);
    assert_eq!(st.chests.jukebox.records[&jb].track, 15);
    assert_eq!(st.chests.jukebox.records[&jb].next_track, 1);
    assert_eq!(st.circuit.level([2, 1, 3]), 15, "比较器应读到唱片信号 15");
    assert_eq!(total_discs(&st, jb, up, PlayerId(1)), 3);

    let due3 = st.chests.jukebox.records[&jb].start_ms + u64::from(disc_duration_ms(15).unwrap());
    while st.world.now_ms() < due3 {
        st.world.step().unwrap();
    }
    st.step_jukeboxes().unwrap();
    assert_eq!(st.chests.jukebox.records[&jb].track, 1);
    assert_eq!(total_discs(&st, jb, up, PlayerId(1)), 3);
    let _ = (TERRAIN_ID, BlockPos::new(0, 1, 0));
}

#[test]
fn right_click_insert_and_eject_conserve_disc_and_clear_signal() {
    let (mut st, jb, up, items) = world_with_jukebox("base:air");
    let player = PlayerId(1);
    st.admit_player(player, None, Default::default(), 0);
    st.players.give(player, DISCS[4].key, 1, 0).unwrap();
    st.chests
        .containers
        .insert(jb, Chest::new(1, items.clone()));

    apply(&mut st, player, "use", "2 1 2", 10).unwrap();
    assert_eq!(st.chests.jukebox.records[&jb].track, 5);
    assert_eq!(total_discs(&st, jb, up, player), 1);

    settle_circuit(&mut st);
    assert_eq!(st.circuit.level([2, 1, 3]), 5);

    apply(&mut st, player, "use", "2 1 2", 20).unwrap();
    assert!(!st.chests.jukebox.records[&jb].playing);
    assert_eq!(total_discs(&st, jb, up, player), 1);
    assert!(st.chests.containers.get(jb).unwrap().slots()[0].is_none());

    settle_circuit(&mut st);
    assert_eq!(st.circuit.level([2, 1, 3]), 0);
}

#[test]
fn unloaded_above_chunk_defers_playlist_and_coord_max_does_not_overflow() {
    let (mut st, jb, up, items) = world_with_jukebox("base:chest");
    let d1 = ItemStack::new(items.id(DISCS[0].key).unwrap(), 1);
    let mut chest_stage = ContainersStage::default();
    let d2 = ItemStack::new(items.id(DISCS[1].key).unwrap(), 1);
    let active = JukeboxState::play_from_chest(1, 0, up, 0, 2);
    let kept = step::advance_due(
        jb,
        d1,
        active,
        AboveChest::Unloaded,
        30_000,
        &items,
        &mut chest_stage,
    );
    assert_eq!(kept, active);
    assert!(mw_runtime::action::Stage::is_empty(&chest_stage));
    let stopped = step::advance_due(
        jb,
        d2,
        active,
        AboveChest::Missing,
        30_000,
        &items,
        &mut chest_stage,
    );
    assert!(!stopped.playing);
    assert!(!stopped.playlist);
    assert!(stopped.finished);

    // Coord::MAX 边界不发生整数溢出，按无上方箱体处理。
    let names = st.block_names_near().unwrap();
    assert!(matches!(
        chest_above_state(&st, &names, [2, Coord::MAX, 2]),
        AboveChest::Missing
    ));
    drop(names);
    let mut top_chest = Chest::new(27, items.clone());
    top_chest.set_slot(0, Some(d1));
    st.chests.containers.insert(up, top_chest);
    st.chests
        .containers
        .insert(jb, Chest::new(1, items.clone()));
    let player = PlayerId(1);
    st.admit_player(player, None, Default::default(), 0);
    st.players.give(player, DISCS[4].key, 1, 0).unwrap();
    apply(&mut st, player, "use", "2 1 2", 10).unwrap();
    assert_eq!(st.chests.jukebox.records[&jb].track, 5);
    assert_eq!(
        st.chests.jukebox.records[&jb].next_track, 0,
        "直插模式不预告箱内下一首"
    );
}
