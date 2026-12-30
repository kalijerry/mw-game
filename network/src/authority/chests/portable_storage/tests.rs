//! 便携折叠储物箱、收纳袋与跨维个人绑定储物箱的服务端权威测试。

use std::sync::Arc;

use mw_items::{ItemStack, PORTABLE_BOX_SLOTS};
use mw_mod_containers::{Chest, ContainersStage, PORTABLE_FLAG};
use mw_mod_player::{InvKind, InvOp, Op};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_sandbox::storage_blocks::{BOUND_CHEST, PORTABLE_BOX};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockRegistry, Chunk, NameTable, AIR};

use crate::authority::block_table::reference;
use crate::authority::chests::portable_storage::res_key;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;

pub(super) fn test_state() -> AuthorityState {
    let reg = reference().unwrap();
    let names = (0..reg.len())
        .map(|i| reg.def(BlockId(i as u32)).unwrap().name.clone())
        .collect();
    let block_names = Arc::new(NameTable::from_names(names));
    let (items, _) = mw_sandbox::builtin().unwrap();
    let item_names = Arc::new(NameTable::from_names(
        items.ids().map(|id| items.get(id).key.clone()).collect(),
    ));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*block_names).clone(),
        Default::default(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    AuthorityState::for_test(
        world,
        block_names,
        item_names,
        Default::default(),
        Default::default(),
    )
}

fn bound(st: &AuthorityState, p: PlayerId) -> mw_items::Inventory {
    st.players.core(p).unwrap().active().bound.clone()
}

/// 绑定箱在背包里的选区，走和线上同一条背包操作。
fn inv_op(st: &mut AuthorityState, p: PlayerId, kind: InvKind, slot: u16, button: u8) {
    let op = InvOp {
        kind,
        slot,
        slot2: 9,
        button,
    };
    let stage = st.players.plan(p, Op::Inv(op), None).unwrap();
    st.players.commit_player(p, stage, 0);
}

/// 把主背包第一格里的 `n` 件经光标放进绑定箱第一格。
fn stow(st: &mut AuthorityState, p: PlayerId, n: u8) {
    let op = InvOp {
        kind: InvKind::Click,
        slot: 0,
        slot2: 0,
        button: 0,
    };
    let stage = st.players.plan(p, Op::Inv(op), None).unwrap();
    st.players.commit_player(p, stage, 0);
    inv_op(st, p, InvKind::Place, 0, n);
    let stage = st.players.plan(p, Op::Inv(op), None).unwrap();
    st.players.commit_player(p, stage, 0);
}

#[test]
fn portable_box_place_comparator_bound_chest_isolation_and_bundle_atomic() {
    let mut st = test_state();
    let items = st.players.reg.clone();
    let bchest_id = st.catalog.block_table.id(BOUND_CHEST).unwrap();
    let pbox_id = st.catalog.block_table.id(PORTABLE_BOX).unwrap();

    let p1 = PlayerId(1);
    let p2 = PlayerId(2);
    st.players.admit(p1, None, [0.0, 64.0, 0.0], 0);
    st.players.admit(p2, None, [0.0, 64.0, 0.0], 0);
    st.players.give(p1, "stone", 32, 0).unwrap();
    st.players.give(p2, "iron_ingot", 10, 0).unwrap();

    // 两名玩家访问个人绑定储物箱严格隔离，脏快照标记持久化。
    stow(&mut st, p1, 20);
    stow(&mut st, p2, 7);
    assert_eq!(bound(&st, p1).get(0).unwrap().count, 20);
    assert_eq!(bound(&st, p2).get(0).unwrap().count, 7);
    assert!(st
        .players
        .dirty()
        .unwrap()
        .iter()
        .any(|(s, _)| s.player == p1 && !s.bound_chest.is_empty()));

    // 绑定箱方块不创建世界坐标容器；便携箱创建时携带 PORTABLE_FLAG。
    let mut stage = ContainersStage::default();
    st.chests
        .create_placed(
            &st.catalog.block_table,
            &[([1, 64, 1], bchest_id)],
            &mut stage,
        )
        .unwrap();
    assert!(mw_runtime::action::Stage::is_empty(&stage));

    st.chests
        .create_placed(
            &st.catalog.block_table,
            &[([2, 64, 2], pbox_id)],
            &mut stage,
        )
        .unwrap();
    st.chests.commit(stage, 0);
    assert!(st.chests.containers.get([2, 64, 2]).unwrap().is_portable());

    // 比较器读数与发射器直接放置带载荷便携箱。
    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    let stone = ItemStack::new(items.id("stone").unwrap(), 64);
    slots[0] = Some(stone);
    let packed = mw_mod_containers::portable::pack_box_item(&items, PORTABLE_BOX, &slots).unwrap();
    let target: [mw_coord::Coord; 3] = [3, 64, 3];
    let cpos = mw_world::ChunkPos::new(
        target[0].div_euclid(mw_coord::coord(mw_world::CHUNK_SIZE)),
        target[1].div_euclid(mw_coord::coord(mw_world::CHUNK_SIZE)),
        target[2].div_euclid(mw_coord::coord(mw_world::CHUNK_SIZE)),
    );
    st.install_with_limit(cpos, Chunk::filled(AIR), 64, &[])
        .unwrap();
    assert!(st.dispense_portable_box(target, packed).unwrap());
    let placed_chest = st.chests.containers.get(target).unwrap();
    assert!(placed_chest.is_portable());
    assert_eq!(placed_chest.slots()[0], Some(stone));
    assert!(st.comparator_level(target) >= 1);

    // 便携箱防套娃键与标记位校验。
    let box_key = res_key(&items, packed);
    assert!(mw_items::storage::is_portable_box_key(&box_key.item));
    let empty_chest = Chest::new(PORTABLE_BOX_SLOTS, items.clone()).with_portable(true);
    assert_eq!(empty_chest.cap_word(), PORTABLE_FLAG);

    // 收纳袋装入权威路径保持物品守恒。
    st.players.give(p1, "bundle", 1, 0).unwrap();
    let bag_slot = (0..36)
        .find(|&i| {
            st.players
                .core(p1)
                .unwrap()
                .active()
                .inv
                .get(i)
                .is_some_and(|s| items.get(s.item).key == "bundle")
        })
        .unwrap();
    let rest = st
        .bundle_insert_slot(p1, bag_slot, ItemStack::new(items.id("stone").unwrap(), 10))
        .unwrap();
    assert_eq!(rest, None);
    let bag_after = st
        .players
        .core(p1)
        .unwrap()
        .active()
        .inv
        .get(bag_slot)
        .unwrap();
    assert_eq!(items.bundle_summary(bag_after).unwrap().used_weight, 10);

    // 模拟跨维度（主世界 -> 炽隙 -> 终境）取出后个人绑定箱仍一致守恒。
    st.players.set_dimension(p1, "base:cinder");
    // 整格取回背包。
    inv_op(&mut st, p1, InvKind::Section, 0, 2);
    st.players.set_dimension(p1, "base:sanctum");
    assert_eq!(bound(&st, p1).get(0), None);
}
