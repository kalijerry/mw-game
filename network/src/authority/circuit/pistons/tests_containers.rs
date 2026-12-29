//! 活塞推动带状态容器（箱子、漏斗、熔炉、锁）与重启持久化测试。

use super::tests::{base_chunks, host, name_at, place, step, world_registry};
use crate::authority::circuit::CircuitHost;
use mw_circuit::{Piece, Switch};
use mw_items::ItemStack;
use mw_mod_containers::{Burn, Chest, ContainersStage};
use mw_runtime::MemoryStore;
use mw_sandbox::signal_names::{SLIME_BLOCK, STICKY_PISTON_BLOCK};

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
