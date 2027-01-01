//! 扩展信号电路权威集成测试：比较器读取容器、铜灯翻转、铁活板门/栅栏门/铜钟信号联动与布块隔音。

use crate::authority::block_table::reference;
use crate::authority::chests::ChestHost;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_circuit::{register_blocks, register_extra_signal_blocks, register_piston_blocks};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Chest;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, NameTable, Registry};
use std::sync::Arc;

fn build_state(edits: &[([i64; 3], &str)]) -> (AuthorityState, Arc<NameTable>) {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg).unwrap();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_sandbox::construction::register_construction_blocks(&mut reg).unwrap();
    mw_sandbox::casting_bed::register_casting_blocks(&mut reg).unwrap();
    register_blocks(&mut reg).unwrap();
    register_piston_blocks(&mut reg).unwrap();
    register_extra_signal_blocks(&mut reg).unwrap();
    let names_vec: Vec<String> = (0..reg.len())
        .map(|i| reg.def(BlockId(i as u32)).unwrap().name.clone())
        .collect();
    let names = Arc::new(NameTable::from_names(names_vec.clone()));
    let id = |name: &str| {
        BlockId(
            names_vec
                .iter()
                .position(|n| n == name)
                .unwrap_or_else(|| panic!("missing block {name}")) as u32,
        )
    };
    let mut chunk = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), id("base:stone"));
        }
    }
    for &([x, y, z], name) in edits {
        chunk.set(LocalPos::new(x as u8, y as u8, z as u8), id(name));
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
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
    (st, names)
}

fn block_name_at(st: &AuthorityState, names: &NameTable, [x, y, z]: [i64; 3]) -> String {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let id = terrain.chunks[&ChunkPos::new(0, 0, 0)].get(LocalPos::new(x as u8, y as u8, z as u8));
    names.names()[id.0 as usize].clone()
}

fn advance_steps(st: &mut AuthorityState, steps: usize) {
    for _ in 0..steps {
        st.world.step().unwrap();
        st.step_circuit().unwrap();
    }
}

#[test]
fn comparator_reads_half_full_chest_and_signal_opens_iron_trapdoor_and_gate() {
    let (mut st, names) = build_state(&[
        ([1, 1, 2], "base:chest"),
        ([2, 1, 2], "base:stone"),
        ([3, 1, 2], "base:signal_compare:west"),
        ([4, 1, 2], "base:signal_wire"),
        ([5, 1, 2], "base:iron_trapdoor"),
        ([4, 1, 3], "base:fence_gate_wood"),
        ([4, 1, 1], "base:copper_bulb"),
    ]);
    let items: Arc<ItemRegistry> = st.dim.chests.items().clone();
    let stone = items.id("stone").unwrap();
    let mut slots = vec![None; 27];
    for slot in slots.iter_mut().take(13) {
        *slot = Some(ItemStack::new(stone, 64));
    }
    slots[13] = Some(ItemStack::new(stone, 32));
    let chest = Chest::from_slots(slots, items.clone());
    st.dim.chests.containers.insert([1, 1, 2], chest);
    let _ = reference().unwrap();

    advance_steps(&mut st, 25);
    assert_eq!(st.dim.circuit.level([4, 1, 2]), 8);
    assert_eq!(
        block_name_at(&st, &names, [5, 1, 2]),
        "base:iron_trapdoor_open"
    );
    assert_eq!(
        block_name_at(&st, &names, [4, 1, 3]),
        "base:fence_gate_wood_open"
    );
    assert_eq!(block_name_at(&st, &names, [4, 1, 1]), "base:copper_bulb_on");
    let _ = BlockPos::new(0, 0, 0);
}

#[test]
fn wool_block_dampens_signal_bell_vibration() {
    let (mut st, names) = build_state(&[
        ([1, 1, 1], "base:signal_block"),
        ([2, 1, 1], "base:bronze_bell"),
        ([4, 1, 1], "base:cloth_white"),
        ([6, 1, 1], "base:vibration_sensor"),
        ([2, 1, 5], "base:vibration_sensor"),
    ]);
    advance_steps(&mut st, 6);
    // (6,1,1) 被布块隔音不触发，(2,1,5) 无遮挡收到频率 15。
    assert_eq!(st.dim.circuit.level([6, 1, 1]), 0);
    assert_eq!(
        block_name_at(&st, &names, [6, 1, 1]),
        "base:vibration_sensor"
    );
    assert_eq!(st.dim.circuit.level([2, 1, 5]), 15);
    assert_eq!(
        block_name_at(&st, &names, [2, 1, 5]),
        "base:vibration_sensor_on"
    );
    // 脉冲持续 10 步后自动归零复位。
    advance_steps(&mut st, 12);
    assert_eq!(st.dim.circuit.level([2, 1, 5]), 0);
    assert_eq!(
        block_name_at(&st, &names, [2, 1, 5]),
        "base:vibration_sensor"
    );
}

#[test]
fn closing_iron_trapdoor_by_signal_recalls_stasis_pearl_below() {
    use crate::authority::{hash_ticket, PlayerMove};
    use crate::dimension::DimScope;
    use mw_mod_vitals::VitalsRec;
    use mw_player::mobility::WARP_PEARL_ITEM_KEY;
    use mw_session::PlayerId;

    let (_, base_names) = build_state(&[]);
    let mut world_names = base_names.names().to_vec();
    let soul_id = BlockId(world_names.len() as u32);
    world_names.push("base:soul_sand".to_owned());
    let id_of = |name: &str| {
        BlockId(
            world_names
                .iter()
                .position(|n| n == name)
                .unwrap_or_else(|| panic!("missing block {name}")) as u32,
        )
    };
    let stone_id = id_of("base:stone");
    let water_id = id_of("base:water");
    let open_id = id_of("base:iron_trapdoor_open");
    let mut chunk = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), stone_id);
        }
    }
    chunk.set(LocalPos::new(6, 0, 2), soul_id);
    for y in 1..=4 {
        chunk.set(LocalPos::new(6, y, 2), water_id);
    }
    chunk.set(LocalPos::new(6, 5, 2), open_id);
    let names = Arc::new(NameTable::from_names(world_names));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let mut st = AuthorityState::for_test(
        set.build(WorldConfig::default()).unwrap(),
        names.clone(),
        Arc::new(NameTable::from_names(vec![])),
        Default::default(),
        Default::default(),
    );
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    st.chests = ChestHost::new(Arc::new(items)).with_sim(Arc::new(recipes), 0);
    let ticket = [88u8; 32];
    let me = PlayerId(1);
    st.server.spawn = Some([2, 1, 2]);
    st.grants
        .grant(hash_ticket(&ticket), me, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(me, None, [2.5, 1.0, 2.5], 0);
    let scope = DimScope::main();
    let joined = st
        .update_presence(&ticket, &scope, Default::default())
        .unwrap();
    st.update_presence(
        &ticket,
        &scope,
        PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )
    .unwrap();
    let cfg = st.life.vitals.state.config().clone();
    st.life.vitals.state.insert(me.0, VitalsRec::fresh(&cfg), 0);
    st.players.give(me, WARP_PEARL_ITEM_KEY, 1, 0).unwrap();

    let pid = st
        .throw_warp_pearl(me, [6.5, 4.9, 2.5], [0.0, -1.0, 0.0])
        .unwrap();
    for _ in 0..10 {
        st.world.step().unwrap();
        st.step_warp_pearls().unwrap();
    }
    assert!(st.warp_pearls.is_stasis(pid));

    st.handle_extra_signals(&[mw_circuit::Change {
        cell: [6, 5, 2],
        old: 15,
        new: 0,
    }])
    .unwrap();
    assert_eq!(block_name_at(&st, &names, [6, 5, 2]), "base:iron_trapdoor");
    assert_eq!(st.warp_pearls.active_count(), 0);
    let feet = st.player_feet(me).unwrap();
    assert!((feet[0] - 6.5).abs() < 0.6 && feet[1] >= 4.0, "{feet:?}");
}
