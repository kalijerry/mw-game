//! 自动化铁轨与功能矿车集成测试：探测/比较器、激活轨、漏斗穿块吸物与远距卸货、动力炉推动与炸药起爆。

use super::*;
use crate::authority::grants::AuthorityGrants;
use crate::authority::policy::BlastAccess;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use crate::authority::TerrainModule;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::hopper::HOPPER_SLOTS;
use mw_mod_containers::Chest;
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_sandbox::rail::{ACTIVATOR_BLOCK, BOOSTER_BLOCK, DETECTOR_BLOCK, RAIL_BLOCK};
use mw_transport::{
    CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND, CART_KIND, CART_TNT_KIND,
};
use mw_world::{BlockPos, Chunk, ChunkPos, LocalPos, NameTable, TicketSource};
use std::sync::Arc;

pub(super) fn make_auth() -> (AuthorityState, Arc<ItemRegistry>) {
    let block_names: Vec<String> = [
        "base:air",
        "base:stone",
        RAIL_BLOCK,
        BOOSTER_BLOCK,
        DETECTOR_BLOCK,
        ACTIVATOR_BLOCK,
        "base:hopper_floor",
        "base:signal_wire",
        "base:signal_compare",
        "base:lever",
        "base:lever_on",
    ]
    .map(String::from)
    .to_vec();
    let item_names: Vec<String> = ["stone", "coal", "iron_ingot"].map(String::from).to_vec();
    let blocks = Arc::new(NameTable::from_names(block_names));
    let items_table = Arc::new(NameTable::from_names(item_names.clone()));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), Default::default()));
    modules.add(DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    let (item_reg, recipe_reg) = mw_sandbox::builtin().unwrap();
    let item_reg = Arc::new(item_reg);
    let recipe_reg = Arc::new(recipe_reg);
    let mut st = AuthorityState::for_test(
        world,
        blocks.clone(),
        items_table,
        Default::default(),
        Default::default(),
    );
    st.catalog.explicit_items = true;
    st.players = crate::authority::players::Players::new(item_reg.clone(), recipe_reg);
    st.chests = crate::authority::chests::ChestHost::new(item_reg.clone());
    st.circuit = crate::authority::circuit::CircuitHost::open(
        &mut mw_runtime::MemoryStore::default(),
        &st.catalog.block_names,
    )
    .unwrap();
    st.grants = AuthorityGrants::new();
    st.grants.set_blast_access(BlastAccess::Everyone);
    (st, item_reg)
}

pub(super) fn put_block(st: &mut AuthorityState, pos: BlockPos, name: &str) {
    let bid = st
        .catalog
        .block_names
        .iter()
        .position(|n| n == name)
        .expect("block registered") as u32;
    let payload = format!("place {} {} {} {}", pos.x, pos.y, pos.z, name).into_bytes();
    let _ = bid;
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload,
        })
        .unwrap();
}

pub(super) fn install_floor(st: &mut AuthorityState, chunk: ChunkPos) {
    let mut c = Chunk::default();
    let stone = mw_world::BlockId(1);
    for x in 0..16u8 {
        for z in 0..16u8 {
            c.set(LocalPos::new(x, 0, z), stone);
        }
    }
    st.install_with_limit(chunk, c, 64, &[chunk]).unwrap();
}

#[test]
fn cart_codec_round_trips_containers_lock_fuel_and_fuse() {
    let (reg, _) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(reg);
    let coal = items.id("coal").unwrap();
    let mut chest = Chest::new(5, items.clone());
    let _ = chest.set_slot(0, Some(ItemStack::new(coal, 12)));
    let mut map = BTreeMap::new();
    map.insert(
        42,
        CartRecord {
            container: Some(chest),
            locked: true,
            fuel_ms: 80_000,
            fuse_ms: Some(1_250),
        },
    );
    let bytes = codec::encode(&map).unwrap();
    let back = codec::decode(&bytes, &items).unwrap();
    let rec = back.get(&42).unwrap();
    assert!(rec.locked);
    assert_eq!(rec.fuel_ms, 80_000);
    assert_eq!(rec.fuse_ms, Some(1_250));
    assert_eq!(rec.container.as_ref().unwrap().total(), 12);
}

#[test]
fn comparator_level_and_refuel_obey_limits() {
    let (reg, _) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(reg);
    let stone = items.id("stone").unwrap();
    let mut empty = Chest::new(27, items.clone());
    assert_eq!(cart_comparator_level(&empty), 0);
    empty.give(ItemStack::new(stone, 1));
    assert_eq!(cart_comparator_level(&empty), 1);
    for i in 0..27 {
        let _ = empty.set_slot(i, Some(ItemStack::new(stone, 64)));
    }
    assert_eq!(cart_comparator_level(&empty), 15);

    let mut furnace = CartRecord::for_kind(CART_FURNACE_KIND, &items).unwrap();
    assert!(refuel_furnace_cart(&mut furnace, "stone").is_none());
    assert!(refuel_furnace_cart(&mut furnace, "coal").is_some());
    assert!(furnace.fuel_ms > 0);
}

#[test]
fn hopper_cart_vacuums_through_solid_block_and_unloads_into_distant_hopper() {
    let (mut st, items) = make_auth();
    // 远距区块 (10, 0, 10) 无在线玩家，仅靠加载票维持活跃模拟。
    let far = ChunkPos::new(10, 0, 10);
    install_floor(&mut st, far);
    st.load_tickets
        .add(TicketSource::Internal, 5, far, 0, 0, None, 0)
        .unwrap();
    st.sync_forced_sim_chunks();
    let bx = far.x * 16 + 4;
    let bz = far.z * 16 + 4;
    // y=1 为静止漏斗，y=2 为普通铁轨，y=3 为整格实心石头，y=4 放掉落物。
    put_block(&mut st, BlockPos::new(bx, 1, bz), "base:hopper_floor");
    put_block(&mut st, BlockPos::new(bx, 2, bz), RAIL_BLOCK);
    put_block(&mut st, BlockPos::new(bx, 3, bz), "base:stone");
    st.chests
        .containers
        .insert([bx, 1, bz], Chest::new(HOPPER_SLOTS, items.clone()));

    let cart_id = st
        .wildlife
        .spawn_vehicle(
            CART_HOPPER_KIND,
            [bx * 1000 + 500, 2125, bz * 1000 + 500],
            0,
        )
        .unwrap();
    st.wildlife.carts.ensure(cart_id, CART_HOPPER_KIND, &items);

    let drop_line = format!(
        "spawn {} {} {} 0 0 0 1 5 0",
        bx * 1000 + 500,
        4000,
        bz * 1000 + 500
    );
    let drev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: drev + 1,
            expected_revision: drev,
            payload: drop_line.into_bytes(),
        })
        .unwrap();

    // 锁定状态下不吸物。
    st.wildlife.carts.records.get_mut(&cart_id).unwrap().locked = true;
    for _ in 0..5 {
        st.world.advance(50).unwrap();
        st.step_adrift().unwrap();
    }
    let left_locked = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1
        .drops
        .iter()
        .map(|d| d.count)
        .sum::<u32>();
    assert_eq!(left_locked, 5, "锁定的漏斗矿车不应吸物");

    // 解锁后穿透 y=3 整格实心方块吸取全部 5 个掉落物，随后自动卸入 y=1 静止漏斗。
    st.wildlife.carts.records.get_mut(&cart_id).unwrap().locked = false;
    for _ in 0..50 {
        st.world.advance(50).unwrap();
        st.step_adrift().unwrap();
    }
    let world_left: u32 = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1
        .drops
        .iter()
        .map(|d| d.count)
        .sum();
    let in_cart = st
        .wildlife
        .carts
        .get(cart_id)
        .unwrap()
        .container
        .as_ref()
        .unwrap()
        .total();
    let in_hopper = st.chests.containers.get([bx, 1, bz]).unwrap().total();
    assert_eq!(world_left, 0, "掉落物应被穿块吸空");
    assert!(in_hopper > 0, "远距加载票区块内应自动卸货入漏斗");
    assert_eq!(world_left + in_cart + in_hopper, 5, "总件数必须严格守恒");
}

#[test]
fn detector_rail_emits_signal_and_comparator_level_and_activator_triggers_carts() {
    let (mut st, items) = make_auth();
    install_floor(&mut st, ChunkPos::new(0, 0, 0));
    put_block(&mut st, BlockPos::new(2, 1, 2), DETECTOR_BLOCK);
    put_block(&mut st, BlockPos::new(3, 1, 2), "base:signal_wire");
    put_block(&mut st, BlockPos::new(2, 1, 3), "base:signal_compare");
    put_block(&mut st, BlockPos::new(6, 1, 2), ACTIVATOR_BLOCK);
    put_block(&mut st, BlockPos::new(6, 1, 3), "base:lever_on");

    let chest_id = st
        .wildlife
        .spawn_vehicle(CART_CHEST_KIND, [2_500, 1_125, 2_500], 0)
        .unwrap();
    let rec = st
        .wildlife
        .carts
        .ensure(chest_id, CART_CHEST_KIND, &items)
        .unwrap();
    rec.container
        .as_mut()
        .unwrap()
        .give(ItemStack::new(items.id("stone").unwrap(), 64));

    let tnt_id = st
        .wildlife
        .spawn_vehicle(CART_TNT_KIND, [6_500, 1_125, 2_500], 0)
        .unwrap();
    st.wildlife.carts.ensure(tnt_id, CART_TNT_KIND, &items);

    let rider_cart = st
        .wildlife
        .spawn_vehicle(CART_KIND, [6_500, 1_125, 2_500], 0)
        .unwrap();
    st.wildlife.set_rider(77, Some(rider_cart));

    for _ in 0..8 {
        st.world.advance(50).unwrap();
        st.step_adrift().unwrap();
        st.step_circuit().unwrap();
    }
    assert_eq!(
        st.circuit.level([3, 1, 2]),
        15,
        "探测铁轨应向信号线输出满信号"
    );
    assert!(
        (1..=14).contains(&st.circuit.level([2, 1, 3])),
        "旁边比较器应读到容器矿车非满非空的模拟满度，实际={}",
        st.circuit.level([2, 1, 3])
    );
    assert!(!st.wildlife.rides(77), "通电激活铁轨应弹下乘客");
    assert!(
        st.wildlife
            .carts
            .get(tnt_id)
            .and_then(|r| r.fuse_ms)
            .is_some(),
        "通电激活铁轨应引燃炸药矿车引信"
    );
}
