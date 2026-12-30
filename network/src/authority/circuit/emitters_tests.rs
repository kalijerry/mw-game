//! 六向侦测器、发射器与投掷器的权威端集成测试。

mod clock;
mod harness;
mod world;

use super::CircuitHost;
use harness::{
    block_at, drop_count, make_host, put_emitter, set_blocks, slot_count, slot_key, step,
};
use mw_items::ItemStack;
use mw_mod_containers::dispenser::EMITTER_SLOTS;
use mw_mod_containers::{Chest, Containers};
use mw_runtime::MemoryStore;

#[test]
fn observer_detects_non_circuit_block_change_and_facing_pair_clocks() {
    let (mut st, _) = make_host();
    st.step_circuit().unwrap();
    set_blocks(
        &mut st,
        &[
            ([5, 5, 5], "base:observer:east"),
            ([6, 5, 5], "base:stone"),
            ([4, 5, 5], "base:signal_wire"),
        ],
    );
    step(&mut st, 2);
    assert_eq!(st.circuit.level([4, 5, 5]), 0);
    set_blocks(&mut st, &[([6, 5, 5], "base:cobble")]);
    step(&mut st, 1);
    assert_eq!(st.circuit.level([4, 5, 5]), 15);
    step(&mut st, 1);
    assert_eq!(st.circuit.level([4, 5, 5]), 0);

    set_blocks(
        &mut st,
        &[
            ([10, 5, 5], "base:observer:east"),
            ([9, 5, 5], "base:signal_wire"),
        ],
    );
    step(&mut st, 1);
    set_blocks(&mut st, &[([11, 5, 5], "base:observer:west")]);
    let mut levels = Vec::new();
    for _ in 0..6 {
        step(&mut st, 1);
        levels.push(st.circuit.level([9, 5, 5]));
    }
    assert_eq!(levels, vec![15, 0, 15, 0, 15, 0]);
}

#[test]
fn dispenser_pours_scoops_water_ignites_tnt_places_vehicles_and_drops_items() {
    let (mut st, reg) = make_host();
    st.step_circuit().unwrap();

    // 倒水与收回水：同一发射器连续两次上升沿。
    let disp = [4, 4, 4];
    put_emitter(
        &mut st,
        &reg,
        disp,
        "base:dispenser:east",
        &[(0, "bucket_water", 1)],
    );
    set_blocks(&mut st, &[([3, 4, 4], "base:lever")]);
    step(&mut st, 1);
    set_blocks(&mut st, &[([3, 4, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(block_at(&st, [5, 4, 4]), "base:water");
    assert_eq!(slot_key(&st, &reg, disp, 0).as_deref(), Some("bucket"));
    set_blocks(&mut st, &[([3, 4, 4], "base:lever")]);
    step(&mut st, 1);
    set_blocks(&mut st, &[([3, 4, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(block_at(&st, [5, 4, 4]), "base:air");
    assert_eq!(
        slot_key(&st, &reg, disp, 0).as_deref(),
        Some("bucket_water")
    );

    // 火把点燃炸药并消耗 1 支火把。
    let tnt_disp = [4, 8, 4];
    put_emitter(
        &mut st,
        &reg,
        tnt_disp,
        "base:dispenser:east",
        &[(0, "torch", 2)],
    );
    set_blocks(
        &mut st,
        &[([5, 8, 4], "base:tnt"), ([3, 8, 4], "base:lever")],
    );
    step(&mut st, 1);
    set_blocks(&mut st, &[([3, 8, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, tnt_disp, 0), 1);
    assert!(!st.unlit_charge([5, 8, 4], "base:tnt_lit"));

    // 裂隙引燃器点燃炸药但不消耗自身。
    let ign_disp = [4, 12, 4];
    put_emitter(
        &mut st,
        &reg,
        ign_disp,
        "base:dispenser:east",
        &[(0, "rift_igniter", 1)],
    );
    set_blocks(
        &mut st,
        &[([5, 12, 4], "base:tnt"), ([3, 12, 4], "base:lever")],
    );
    step(&mut st, 1);
    set_blocks(&mut st, &[([3, 12, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, ign_disp, 0), 1);
    assert!(!st.unlit_charge([5, 12, 4], "base:tnt_lit"));

    // 矿车放到铁轨上；普通圆石作为掉落物吐出。
    let cart_disp = [10, 4, 4];
    put_emitter(
        &mut st,
        &reg,
        cart_disp,
        "base:dispenser:east",
        &[(0, "cart", 1), (1, "cobble", 2)],
    );
    set_blocks(
        &mut st,
        &[([11, 4, 4], "base:rail"), ([9, 4, 4], "base:lever")],
    );
    step(&mut st, 1);
    set_blocks(&mut st, &[([9, 4, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, cart_disp, 0), 0);
    assert_eq!(st.wildlife.active_of(mw_transport::CART_KIND).len(), 1);
    set_blocks(&mut st, &[([9, 4, 4], "base:lever")]);
    step(&mut st, 1);
    set_blocks(&mut st, &[([9, 4, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(drop_count(&st), 1);
    assert_eq!(slot_count(&st, cart_disp, 1), 1);

    // 船放到水上。
    let boat_disp = [10, 8, 4];
    put_emitter(
        &mut st,
        &reg,
        boat_disp,
        "base:dispenser:east",
        &[(0, "boat", 1)],
    );
    set_blocks(
        &mut st,
        &[([11, 8, 4], "base:water"), ([9, 8, 4], "base:lever")],
    );
    step(&mut st, 1);
    set_blocks(&mut st, &[([9, 8, 4], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, boat_disp, 0), 0);
    assert_eq!(st.wildlife.active_of(mw_transport::BOAT_KIND).len(), 1);
}

#[test]
fn dropper_vertical_elevator_transfers_without_loss_and_persists_cursor() {
    let (mut st, reg) = make_host();
    st.step_circuit().unwrap();
    let (bot, top, chest) = ([2, 2, 2], [2, 3, 2], [2, 4, 2]);
    put_emitter(&mut st, &reg, bot, "base:dropper:up", &[(0, "cobble", 1)]);
    put_emitter(&mut st, &reg, top, "base:dropper:up", &[]);
    set_blocks(
        &mut st,
        &[
            (chest, "base:chest"),
            ([1, 2, 2], "base:lever"),
            ([1, 3, 2], "base:lever"),
        ],
    );
    st.chests
        .containers
        .insert(chest, Chest::new(27, reg.clone()));
    step(&mut st, 1);

    set_blocks(&mut st, &[([1, 2, 2], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, bot, 0), 0);
    assert_eq!(slot_count(&st, top, 0), 1);
    assert_eq!(drop_count(&st), 0);

    let mut store = MemoryStore::default();
    st.circuit.save(&mut store).unwrap();
    let chest_bytes = st.chests.containers.encode().unwrap();
    let mut again = make_host().0;
    again.circuit = CircuitHost::open(&mut store, &st.catalog.block_names).unwrap();
    again.chests.containers = Containers::decode(&chest_bytes, reg.clone()).unwrap();
    assert_eq!(again.circuit.site().emitter_next_slot(bot), 1);
    assert_eq!(slot_count(&again, top, 0), 1);

    set_blocks(&mut st, &[([1, 3, 2], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, top, 0), 0);
    assert_eq!(slot_count(&st, chest, 0), 1);
    assert_eq!(drop_count(&st), 0);

    // 填满顶箱后再次触发 top，物品留在 top 内，不掉落不扣件。
    st.chests.containers.set_slots(
        chest,
        vec![Some(ItemStack::new(reg.id("cobble").unwrap(), 64)); 27],
    );
    let mut s = vec![None; EMITTER_SLOTS];
    s[0] = Some(ItemStack::new(reg.id("cobble").unwrap(), 1));
    st.chests.containers.set_slots(top, s);
    set_blocks(&mut st, &[([1, 3, 2], "base:lever")]);
    step(&mut st, 1);
    set_blocks(&mut st, &[([1, 3, 2], "base:lever_on")]);
    step(&mut st, 1);
    assert_eq!(slot_count(&st, top, 0), 1);
    assert_eq!(drop_count(&st), 0);
}
