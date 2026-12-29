//! 活塞推动带状态容器（箱子、漏斗、熔炉、锁）与重启持久化测试。

use super::tests::{base_chunks, host, name_at, place, step, world_registry};
use crate::authority::circuit::CircuitHost;
use crate::authority::frontier_loot::FrontierChestKind;
use mw_circuit::{Piece, Switch};
use mw_items::ItemStack;
use mw_mod_containers::{disposal::Disposal, Burn, Chest, ContainersStage};
use mw_runtime::MemoryStore;
use mw_sandbox::signal_names::{PISTON_BLOCK, PISTON_HEAD_BLOCK, SLIME_BLOCK, STICKY_PISTON_BLOCK};
use mw_session::PlayerId;
use mw_sites::CHEST_AQUEDUCT_VAULT;
use mw_world::{BlockPos, Chunk, HORIZONTAL_LIMIT};

#[test]
fn atomic_push_and_pull_preserves_chest_hopper_furnace_contents_and_revs() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let items = st.chests.items().clone();
    let cobble = items.id("cobble").unwrap();
    let iron = items.id("iron_ingot").unwrap();
    let p_sticky = format!("{STICKY_PISTON_BLOCK}:east");
    let lever_on = Piece::Switch(Switch::Lever, true).name();
    let lever_off = Piece::Switch(Switch::Lever, false).name();

    let (chest_at, slime_at, hopper_at) = ([2, 4, 0], [1, 4, 0], [2, 4, 1]);
    place(
        &mut st,
        &names,
        &[
            ([0, 4, 0], &p_sticky),
            (slime_at, SLIME_BLOCK),
            (chest_at, "base:chest"),
            ([1, 4, 1], SLIME_BLOCK),
            (hopper_at, "base:hopper"),
        ],
    );
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(cobble, 64));
    slots[5] = Some(ItemStack::new(iron, 12));
    st.chests
        .containers
        .insert(chest_at, Chest::from_slots(slots, items.clone()));
    let mut hslots = vec![None; 5];
    hslots[0] = Some(ItemStack::new(iron, 7));
    st.chests
        .containers
        .insert(hopper_at, Chest::from_slots(hslots, items.clone()));
    let furn_at = [2, 5, 0];
    place(
        &mut st,
        &names,
        &[([1, 5, 0], SLIME_BLOCK), (furn_at, "base:furnace")],
    );
    st.chests.containers.insert(
        furn_at,
        Chest::furnace(
            vec![Some(ItemStack::new(cobble, 9)), None, None, None],
            Burn::default(),
            items,
        ),
    );
    let mut lock_stage = ContainersStage::default();
    lock_stage.set_access(chest_at, Some(mw_mod_containers::Access::placed(42)));
    st.chests.commit(lock_stage, 0);
    let old_chest_rev = st.chests.pos_rev(chest_at);
    let old_dest_rev = st.chests.pos_rev([3, 4, 0]);

    step(&mut st, 2);
    place(&mut st, &names, &[([-1, 4, 0], &lever_on)]);
    step(&mut st, 4);

    for moved in [[3, 4, 0], [3, 4, 1], [3, 5, 0]] {
        assert_ne!(name_at(&st, &names, moved), "base:air");
    }
    assert!(st.chests.containers.get(chest_at).is_none());
    let moved_chest = st.chests.containers.get([3, 4, 0]).expect("箱子应原子搬移");
    assert_eq!(moved_chest.slots()[0].unwrap().count, 64);
    assert_eq!(moved_chest.slots()[5].unwrap().count, 12);
    assert_eq!(
        st.chests.containers.locks.get([3, 4, 0]).map(|a| a.owner()),
        Some(42)
    );
    assert!(st.chests.pos_rev(chest_at) > old_chest_rev);
    assert!(st.chests.pos_rev([3, 4, 0]) > old_dest_rev);
    assert!(!st.circuit.pistons.motions().is_empty());
    assert_eq!(
        st.chests.containers.get([3, 4, 1]).unwrap().slots()[0]
            .unwrap()
            .count,
        7
    );
    assert!(st.chests.containers.get([3, 5, 0]).unwrap().is_furnace());
    assert_eq!(
        st.chests.containers.get([3, 5, 0]).unwrap().slots()[0]
            .unwrap()
            .count,
        9
    );

    let mut store = MemoryStore::default();
    st.circuit.save(&mut store).unwrap();
    let saved_chests = st.chests.containers.encode_records().unwrap();
    let reopened = CircuitHost::open(&mut store, names.names()).unwrap();
    assert!(reopened.pistons.extended().contains(&[0, 4, 0]));
    assert!(!saved_chests.is_empty());

    place(&mut st, &names, &[([-1, 4, 0], &lever_off)]);
    step(&mut st, 4);
    assert_eq!(
        st.chests.containers.get(chest_at).unwrap().slots()[0]
            .unwrap()
            .count,
        64
    );
    assert_eq!(
        st.chests.containers.get(hopper_at).unwrap().slots()[0]
            .unwrap()
            .count,
        7
    );
    assert_eq!(
        st.chests.containers.get(furn_at).unwrap().slots()[0]
            .unwrap()
            .count,
        9
    );
}

#[test]
fn same_tick_perpendicular_relay_preserves_container_lock_disposal_and_loot() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let items = st.chests.items().clone();
    let cobble = items.id("cobble").unwrap();
    let iron = items.id("iron_ingot").unwrap();
    let p_east = format!("{PISTON_BLOCK}:east");
    let p_south = format!("{PISTON_BLOCK}:south");
    let on = Piece::Switch(Switch::Lever, true).name();

    let (orig, mid, dest) = ([1, 4, 0], [2, 4, 0], [2, 4, 1]);
    place(
        &mut st,
        &names,
        &[
            ([0, 4, 0], &p_east),
            (orig, "base:chest"),
            ([2, 4, -1], &p_south),
        ],
    );
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(cobble, 33));
    slots[3] = Some(ItemStack::new(iron, 5));
    st.chests
        .containers
        .insert(orig, Chest::from_slots(slots, items));
    let mut stage = ContainersStage::default();
    stage.set_access(orig, Some(mw_mod_containers::Access::placed(77)));
    let mut disposal = Disposal::default();
    disposal
        .append(0, mw_runtime::action::ResKey::plain("cobble"), 4)
        .unwrap();
    stage.set_disposal(orig, disposal);
    st.chests.commit(stage, 0);
    let kind = FrontierChestKind::Dungeon {
        archetype: 1,
        room_tag: CHEST_AQUEDUCT_VAULT,
    };
    st.chests.loot_chests.insert(orig, kind);

    step(&mut st, 2);
    // 同刻触发 A([0,4,0] 东) 与 B([2,4,-1] 南)，接力将容器从 orig 推经 mid 到 dest。
    place(&mut st, &names, &[([-1, 4, 0], &on), ([2, 4, -2], &on)]);
    step(&mut st, 4);

    assert_eq!(name_at(&st, &names, dest), "base:chest");
    assert_eq!(
        name_at(&st, &names, mid),
        format!("{PISTON_HEAD_BLOCK}:south")
    );
    for empty in [orig, mid] {
        assert!(st.chests.containers.get(empty).is_none());
        assert!(st.chests.containers.locks.get(empty).is_none());
        assert!(st.chests.containers.disposals.get(empty).is_none());
        assert!(!st.chests.loot_chests.contains_key(&empty));
    }
    let moved = st
        .chests
        .containers
        .get(dest)
        .expect("接力后的箱子不得丢失");
    assert_eq!(moved.slots()[0].unwrap().count, 33);
    assert_eq!(moved.slots()[3].unwrap().count, 5);
    assert_eq!(
        st.chests.containers.locks.get(dest).map(|a| a.owner()),
        Some(77)
    );
    assert_eq!(
        st.chests
            .containers
            .disposals
            .get(dest)
            .map(|d| d.summary(0).stacks),
        Some(1)
    );
    assert_eq!(st.chests.loot_chests.get(&dest).copied(), Some(kind));
}

#[test]
fn player_displacement_rejects_wall_squeeze_and_world_boundary() {
    let (_, names) = world_registry();
    let mut st = host(base_chunks(), names.clone());
    step(&mut st, 2);

    let p_east = format!("{PISTON_BLOCK}:east");
    let on = Piece::Switch(Switch::Lever, true).name();
    let wall_player = PlayerId(1);
    place(
        &mut st,
        &names,
        &[([0, 5, 0], &p_east), ([2, 5, 0], "base:cobble")],
    );
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&[wall_player.0 as u8; 32]),
            wall_player,
            1,
            BlockPos::new(1, 5, 0).chunk(),
        )
        .unwrap();
    st.stand_for_test(wall_player, [1.5, 5.0, 0.5]);
    step(&mut st, 2);
    place(&mut st, &names, &[([-1, 5, 0], &on)]);
    step(&mut st, 4);
    let wall_feet = st
        .online_feet()
        .into_iter()
        .find(|(id, _)| *id == wall_player)
        .unwrap()
        .1;
    assert_eq!(wall_feet, [1.5, 5.0, 0.5]);

    // 边界检查：即使两侧区块都已载入，越过 HORIZONTAL_LIMIT 或非有限值也一律拒绝。
    let mut chunks = base_chunks();
    let edge = HORIZONTAL_LIMIT;
    chunks.insert(BlockPos::new(edge - 1, 5, 0).chunk(), Chunk::default());
    chunks.insert(BlockPos::new(edge, 5, 0).chunk(), Chunk::default());
    let mut st_edge = host(chunks, names.clone());
    step(&mut st_edge, 2);
    let edge_player = PlayerId(2);
    place(&mut st_edge, &names, &[([edge - 2, 5, 0], &p_east)]);
    st_edge
        .grants
        .grant(
            crate::authority::grants::hash_ticket(&[edge_player.0 as u8; 32]),
            edge_player,
            1,
            BlockPos::new(edge - 1, 5, 0).chunk(),
        )
        .unwrap();
    st_edge.stand_for_test(edge_player, [edge as f64 - 0.5, 5.0, 0.5]);
    step(&mut st_edge, 2);
    place(&mut st_edge, &names, &[([edge - 3, 5, 0], &on)]);
    step(&mut st_edge, 4);
    let edge_feet = st_edge
        .online_feet()
        .into_iter()
        .find(|(id, _)| *id == edge_player)
        .unwrap()
        .1;
    assert_eq!(edge_feet, [edge as f64 - 0.5, 5.0, 0.5]);

    let snap = st_edge
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .unwrap()
        .1;
    assert!(!super::guards::body_clear_at(
        &snap.chunks,
        &st_edge.catalog.block_table,
        [f64::NAN, 5.0, 0.5],
    ));
    assert!(!super::guards::body_clear_at(
        &snap.chunks,
        &st_edge.catalog.block_table,
        [edge as f64 + 0.5, 5.0, 0.5],
    ));
}
