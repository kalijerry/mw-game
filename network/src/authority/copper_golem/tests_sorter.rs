//! 4 路 1 格宽信号锁存物品分拣阵列与三级金粒→金锭→金块自动合成线集成测试。

use super::tests::{chest_total, place, step, test_host, test_registry};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::crafter::{CRAFTER_BLOCK, CRAFTER_OUTPUT, CRAFTER_SLOTS};
use mw_mod_containers::hopper::{HOPPER_PERIOD_MS, HOPPER_SLOTS};
use mw_mod_containers::{crafter_signal, fullness_signal, Chest, Memory};

#[test]
fn four_lane_one_wide_signal_latched_item_sorter_routes_four_items() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let kinds = ["iron_ingot", "copper_ingot", "coal", "cobble"];
    let filler = items.id("stick").unwrap();
    // 4 条 1 格宽信号锁存通道（隔列 z = 0, 2, 4, 6 接比较器侧输入门限 2）：
    // 每路：顶入流 -> 过滤漏斗（满度 2 时下漏斗被反相器锁定，>=3 时解锁）-> 下层漏斗 -> 分类箱。
    for (lane, &kind) in kinds.iter().enumerate() {
        let z = (lane * 2) as Coord;
        let filter_h = [2, 3, z];
        let lower_h = [2, 2, z];
        let out_c = [2, 1, z];
        let comp = [3, 3, z];
        let inv = [4, 3, z];
        let side_src = [3, 3, z + 1];
        place(
            &mut st,
            &names,
            &[
                (filter_h, "base:hopper_west"),
                (lower_h, "base:hopper_floor"),
                (out_c, "base:chest"),
                (comp, "base:signal_compare_subtract:east"),
                (inv, "base:signal_inverter:east"),
                ([5, 3, z], "base:signal_wire"),
                ([5, 2, z], "base:signal_wire"),
                ([4, 2, z], "base:signal_wire"),
                ([3, 2, z], "base:signal_wire"),
                ([2, 4, z], "base:hopper_floor"),
            ],
        );
        // 阈值 2 放在比较器南侧。
        st.circuit.site_mut().set_port(side_src, 0x3f, 0);
        st.circuit.site_mut().drive_port(side_src, 5, 2, 0);
        let mut fc = Chest::new(HOPPER_SLOTS, items.clone());
        fc.set_slot(0, Some(ItemStack::new(items.id(kind).unwrap(), 41)));
        for s in 1..5 {
            fc.set_slot(s, Some(ItemStack::new(filler, 1)));
        }
        assert_eq!(fullness_signal(fc.slots(), &items), 2, "基线满度为 2");
        st.chests.containers.insert(filter_h, fc);
        st.chests
            .containers
            .insert(lower_h, Chest::new(HOPPER_SLOTS, items.clone()));
        st.chests
            .containers
            .insert(out_c, Chest::new(27, items.clone()));
        let mut tc = Chest::new(HOPPER_SLOTS, items.clone());
        tc.set_slot(0, Some(ItemStack::new(items.id(kind).unwrap(), 3)));
        st.chests.containers.insert([2, 4, z], tc);
    }
    step(&mut st, (HOPPER_PERIOD_MS / 50) as usize);
    for (lane, &kind) in kinds.iter().enumerate() {
        let z = (lane * 2) as Coord;
        let lvl = st.circuit.site_mut().meter([2, 3, z]);
        assert!(lvl >= 2, "{kind} 满度读数应 >= 2，实际 {lvl}");
    }
    step(&mut st, 80);
    for (lane, &kind) in kinds.iter().enumerate() {
        let z = (lane * 2) as Coord;
        let got = chest_total(&st, [2, 1, z], kind);
        let keep = chest_total(&st, [2, 3, z], kind);
        assert!(
            got >= 1 && keep >= 1,
            "{kind} 分拣结果异常: out={got}, filter={keep}"
        );
        for (other_lane, &other) in kinds.iter().enumerate() {
            if other_lane != lane {
                assert_eq!(
                    chest_total(&st, [2, 1, z], other),
                    0,
                    "{kind} 通道不得串入 {other}"
                );
            }
        }
    }
}

#[test]
fn crafter_disabled_slots_comparator_and_three_stage_gold_line() {
    let (_, names) = test_registry();
    let (mut st, items, recipes) = test_host(names.clone());
    let in_chest: [Coord; 3] = [1, 6, 0];
    let h1: [Coord; 3] = [1, 5, 0];
    let c1: [Coord; 3] = [2, 5, 0];
    let h2: [Coord; 3] = [2, 4, 0];
    let c2: [Coord; 3] = [2, 3, 0];
    let h3: [Coord; 3] = [2, 2, 0];
    let out_chest: [Coord; 3] = [2, 1, 0];
    place(
        &mut st,
        &names,
        &[
            (in_chest, "base:chest"),
            (h1, "base:hopper_east"),
            (c1, CRAFTER_BLOCK),
            (h2, "base:hopper_floor"),
            (c2, CRAFTER_BLOCK),
            (h3, "base:hopper_floor"),
            (out_chest, "base:chest"),
            ([2, 5, 1], "base:signal_compare:south"),
        ],
    );
    let mut input = Chest::new(27, items.clone());
    input.set_slot(
        0,
        Some(ItemStack::new(items.id("gold_nugget").unwrap(), 64)),
    );
    input.set_slot(
        1,
        Some(ItemStack::new(items.id("gold_nugget").unwrap(), 17)),
    );
    st.chests.containers.insert(in_chest, input);
    st.chests
        .containers
        .insert(h1, Chest::new(HOPPER_SLOTS, items.clone()));
    st.chests
        .containers
        .insert(h2, Chest::new(HOPPER_SLOTS, items.clone()));
    st.chests
        .containers
        .insert(h3, Chest::new(HOPPER_SLOTS, items.clone()));
    st.chests
        .containers
        .insert(out_chest, Chest::new(27, items.clone()));
    let m1 = Memory::of(recipes.get("gold_ingot_from_nuggets").unwrap(), &items).unwrap();
    let m2 = Memory::of(recipes.get("gold_block").unwrap(), &items).unwrap();
    st.chests.containers.insert(
        c1,
        Chest::new(CRAFTER_SLOTS, items.clone()).with_memory(Some(m1)),
    );
    st.chests.containers.insert(
        c2,
        Chest::new(CRAFTER_SLOTS, items.clone()).with_memory(Some(m2)),
    );
    let mut dis_mem = Memory::empty();
    for i in 1..9 {
        dis_mem.toggle_disabled(i);
    }
    let empty_slots = vec![None; CRAFTER_SLOTS];
    assert_eq!(crafter_signal(&empty_slots, Some(&dis_mem)), 8);
    assert_eq!(CRAFTER_OUTPUT, 9);

    step(&mut st, 1_600);
    assert_eq!(
        chest_total(&st, out_chest, "gold_block"),
        1,
        "81 金粒经三级线压成 1 金块"
    );
    assert_eq!(chest_total(&st, in_chest, "gold_nugget"), 0);
}
