//! 铜箱氧化/涂蜡/刮除、铜傀儡召唤/巡检分拣/空手吐物/氧化凝固雕像/刮除复苏与存档持久化测试。

use super::interact::{interact_golem, try_summon_on_place};
use super::tests::{block_name, chest_total, place, step, test_host, test_registry};
use super::{CopperGolemHost, CHEST_OXIDATION_STEP_MS, IDLE_MS, OXIDATION_STEP_MS};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::Chest;
use mw_runtime::MemoryStore;
use mw_sandbox::copper_golem::{
    copper_chest_name, copper_chest_state, copper_statue_name, CARVED_PUMPKIN_BLOCK, COPPER_BLOCK,
};
use mw_session::PlayerId;

#[test]
fn copper_golem_summon_sort_spit_oxidize_statue_revive_and_persist() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let base: [Coord; 3] = [0, 2, 0];
    let head: [Coord; 3] = [0, 3, 0];
    let copper_c: [Coord; 3] = [2, 2, 0];
    let iron_c: [Coord; 3] = [6, 2, 0];
    let empty_c: [Coord; 3] = [4, 2, 0];
    place(
        &mut st,
        &names,
        &[
            (base, COPPER_BLOCK),
            (head, CARVED_PUMPKIN_BLOCK),
            (copper_c, copper_chest_name(0, false)),
            (empty_c, "base:chest"),
            (iron_c, "base:trapped_chest"),
        ],
    );
    let gid = try_summon_on_place(&mut st, head, CARVED_PUMPKIN_BLOCK)
        .unwrap()
        .expect("铜块上放雕瓜应召唤铜傀儡");
    assert_eq!(block_name(&st, &names, base), "base:air");
    assert_eq!(block_name(&st, &names, head), "base:air");

    let mut cc = Chest::new(27, items.clone());
    cc.set_slot(0, Some(ItemStack::new(items.id("iron_ingot").unwrap(), 20)));
    st.chests.containers.insert(copper_c, cc);
    let mut ic = Chest::new(27, items.clone());
    ic.set_slot(0, Some(ItemStack::new(items.id("iron_ingot").unwrap(), 2)));
    st.chests.containers.insert(iron_c, ic);
    st.chests
        .containers
        .insert(empty_c, Chest::new(27, items.clone()));

    // 铜傀儡应先取至多 16 件（500ms），再优先投递进已有同类物品的陷阱箱（1000ms，即使空箱更近）。
    step(&mut st, 10);
    assert_eq!(
        chest_total(&st, copper_c, "iron_ingot"),
        4,
        "单轮至多取 16 件"
    );
    step(&mut st, 10);
    assert_eq!(
        chest_total(&st, iron_c, "iron_ingot"),
        18,
        "优先投递同类陷阱箱"
    );
    assert_eq!(
        chest_total(&st, empty_c, "iron_ingot"),
        0,
        "不得抢投较近空箱"
    );

    // 续跑一轮清空剩余 4 件。
    step(&mut st, 25);
    assert_eq!(chest_total(&st, copper_c, "iron_ingot"), 0);
    assert_eq!(chest_total(&st, iron_c, "iron_ingot"), 22);

    // 塞入一件手持物，测试存档往返保留手持物与氧化度，以及空手交互吐出。
    let live = st.copper_golems.golems.get_mut(&gid).unwrap();
    live.oxidation = 2;
    live.held = Some(super::HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: 3,
    });
    let mut store = MemoryStore::default();
    st.copper_golems.save(&mut store).unwrap();
    let loaded = CopperGolemHost::open(&mut store).unwrap();
    let kept = loaded.golems.get(&gid).unwrap();
    assert_eq!(kept.oxidation, 2);
    assert_eq!(kept.held.as_ref().map(|h| h.count), Some(3));

    assert!(interact_golem(&mut st, PlayerId(1), gid, None, false).unwrap());
    assert!(st.copper_golems.golems.get(&gid).unwrap().held.is_none());

    // 氧化到第 3 档再越过阈值凝固为雕像，比较器信号 1..=4 循环，再以斧头思路唤醒为第 2 档。
    let g = st.copper_golems.golems.get_mut(&gid).unwrap();
    g.oxidation = 3;
    g.ox_timer_ms = OXIDATION_STEP_MS;
    g.last_step_ms = 0;
    step(&mut st, 15);
    assert!(
        !st.copper_golems.golems.contains_key(&gid),
        "彻底氧化后应凝固为雕像"
    );
    let (&statue_pos, &pose) = st.copper_golems.statues.iter().next().unwrap();
    assert_eq!(
        block_name(&st, &names, statue_pos),
        copper_statue_name(3, false)
    );
    assert_eq!(pose, 0);
    assert_eq!(st.copper_golems.statue_signal(statue_pos), 1);
    assert_eq!(st.copper_golems.cycle_statue_pose(statue_pos), 1);
    assert_eq!(st.copper_golems.statue_signal(statue_pos), 2);
    assert_eq!(st.copper_golems.cycle_statue_pose(statue_pos), 2);
    assert_eq!(st.copper_golems.statue_signal(statue_pos), 3);
    assert_eq!(st.copper_golems.cycle_statue_pose(statue_pos), 3);
    assert_eq!(st.copper_golems.statue_signal(statue_pos), 4);
    assert_eq!(st.copper_golems.cycle_statue_pose(statue_pos), 0);
    assert_eq!(st.copper_golems.statue_signal(statue_pos), 1);

    // 模拟斧头刮除氧化雕像后复活。
    let air = super::tests::id_of(&names, "base:air");
    assert!(st.land_block_edits(vec![(
        mw_world::BlockPos::new(statue_pos[0], statue_pos[1], statue_pos[2]),
        air
    )]));
    st.copper_golems.statues.remove(&statue_pos);
    let now = st.world.now_ms();
    let revived = st.copper_golems.spawn_at(statue_pos, 2, now).unwrap();
    assert_eq!(st.copper_golems.golems[&revived].oxidation, 2);
}

#[test]
fn copper_chest_oxidizes_while_waxed_stays_clean_and_golem_caps_visits_at_ten() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let unwaxed: [Coord; 3] = [0, 2, 0];
    let waxed: [Coord; 3] = [2, 2, 0];
    place(
        &mut st,
        &names,
        &[
            (unwaxed, copper_chest_name(0, false)),
            (waxed, copper_chest_name(0, true)),
        ],
    );
    let mut uc = Chest::new(27, items.clone());
    uc.set_slot(
        0,
        Some(ItemStack::new(items.id("copper_ingot").unwrap(), 5)),
    );
    st.chests.containers.insert(unwaxed, uc);
    let mut wc = Chest::new(27, items.clone());
    wc.set_slot(
        0,
        Some(ItemStack::new(items.id("copper_ingot").unwrap(), 5)),
    );
    st.chests.containers.insert(waxed, wc);

    st.copper_golems
        .chest_ox
        .insert(unwaxed, CHEST_OXIDATION_STEP_MS);
    st.copper_golems.last_chest_tick_ms = Some(0);
    step(&mut st, 2);
    assert_eq!(
        copper_chest_state(block_name(&st, &names, unwaxed)),
        Some((1, false))
    );
    assert_eq!(
        copper_chest_state(block_name(&st, &names, waxed)),
        Some((0, true))
    );
    assert_eq!(
        chest_total(&st, unwaxed, "copper_ingot"),
        5,
        "氧化不丢箱内物品"
    );

    // 放 12 只装满不同杂物的箱子，铜傀儡持有铜锭时访问满 10 只后进入 7 秒闲置冷却。
    for i in 0..12 {
        let p = [4 + i, 2, 0];
        place(&mut st, &names, &[(p, "base:chest")]);
        let mut c = Chest::new(27, items.clone());
        c.set_slot(0, Some(ItemStack::new(items.id("cobble").unwrap(), 1)));
        st.chests.containers.insert(p, c);
    }
    let gid = st.copper_golems.spawn_at([0, 2, 2], 0, 0).unwrap();
    st.copper_golems.golems.get_mut(&gid).unwrap().held = Some(super::HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: 1,
    });
    st.copper_golems.golems.get_mut(&gid).unwrap().waxed = true;
    step(&mut st, 150);
    let rec = &st.copper_golems.golems[&gid];
    assert!(rec.held.is_some(), "全是不匹配的非空箱，物品仍在傀儡手中");
    assert!(
        rec.idle_until_ms > st.world.now_ms(),
        "访问 10 只后进入 7 秒冷却"
    );
    assert!(rec.idle_until_ms <= st.world.now_ms() + IDLE_MS + 500);
}
