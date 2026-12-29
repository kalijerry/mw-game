//! 联机机器窗口适配：服务端的配方列表变成配方按钮，点击记成选择。

use super::*;
use mw_play::{default_items, RecipeRow};

fn window(state: WindowState) -> MachineWindow {
    MachineWindow {
        feed: Default::default(),
        rev: 1,
        state,
        reason: 0,
        reason_item: String::new(),
        missing: Vec::new(),
        progress: (0, 0),
        energy: 0,
        inputs: vec![],
        outputs: vec![],
        generator: None,
        recipes: vec![
            RecipeRow {
                id: 7,
                inputs: vec![("iron_ingot".into(), 2)],
                outputs: vec![("gear".into(), 1)],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
            RecipeRow {
                id: 9,
                inputs: vec![("no_such_item".into(), 1)],
                outputs: vec![("gear".into(), 1)],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
        ],
        choice: Some(7),
        must_pick: false,
        valve: None,
        meter: None,
        outages: None,
        pumped: None,
        faces: 0,
        tanks: Vec::new(),
        page: Vec::new(),
        process: None,
    }
}

#[test]
fn recipes_become_a_button_and_a_click_is_remembered() {
    let (items, _) = default_items().unwrap();
    let mut a = Adapter::new(&items, &window(WindowState::Idle), "装配机");
    let pick = a.recipes().expect("有配方就有按钮");
    assert_eq!(pick.options.len(), 1, "含未知物品的配方不列出");
    assert_eq!(pick.options[0].id, 7);
    assert_eq!(pick.current, Some(7));
    assert_eq!(a.chosen, None);
    a.choose_recipe(None);
    assert_eq!(a.chosen, Some(None));
    assert_eq!(a.recipes().unwrap().current, None, "点过之后按钮显示新选择");
}

#[test]
fn generators_have_no_recipe_button() {
    let (items, _) = default_items().unwrap();
    let mut w = window(WindowState::Running);
    w.generator = Some(mw_play::GeneratorWindow {
        output: (0, 10),
        free: false,
        fuel: (0, 100),
        fuel_items: vec![("coal".into(), 4000)],
    });
    assert!(Adapter::new(&items, &w, "发电机").recipes().is_none());
}

#[test]
fn taking_from_slots_becomes_withdraw_and_take_and_placing_becomes_put() {
    let (items, _) = default_items().unwrap();
    let (ingot, gear, coal) = (
        items.id("iron_ingot").unwrap(),
        items.id("gear").unwrap(),
        items.id("coal").unwrap(),
    );
    let mut w = window(WindowState::Idle);
    w.inputs = vec![("iron_ingot".into(), 3)];
    w.outputs = vec![("gear".into(), 2)];
    w.recipes[0].inputs.push(("coal".into(), 1));
    let mut a = Adapter::new(&items, &w, "装配机");
    let none = a.deltas();
    assert!(none.put.is_empty() && none.took.is_empty() && none.withdrawn.is_empty());
    // 输入格 0 取走 2 个铁锭，输出格全取走，输入格 1 放进 5 个煤。
    a.slots.set(0, Some(mw_items::ItemStack::new(ingot, 1)));
    a.slots.set(a.cells.inputs, None);
    a.slots.set(1, Some(mw_items::ItemStack::new(coal, 5)));
    let d = a.deltas();
    assert_eq!(d.withdrawn, [(ingot.0, 2)]);
    assert_eq!(d.took, [(gear.0, 2)]);
    assert_eq!(d.put, [(coal.0, 5)]);
}

#[test]
fn cover_hall_flag_is_forwarded_to_the_machine_model() {
    let (items, _) = default_items().unwrap();
    let w = window(WindowState::Idle);
    assert!(!Adapter::new(&items, &w, "设备").can_cover_hall());
    assert!(Adapter::new(&items, &w, "设备")
        .with_hall(true)
        .can_cover_hall());
}

/// 只走流体的机器没有物品格，每个罐一根液槽。
#[test]
fn a_fluid_machine_shows_tanks_and_no_item_slots() {
    let (items, _) = default_items().unwrap();
    let mut w = window(WindowState::Idle);
    w.recipes = vec![RecipeRow {
        id: 1,
        inputs: vec![],
        outputs: vec![],
        fluid_inputs: vec![],
        fluid_outputs: vec![],
    }];
    let tank = |output, fluid: &str, amount| mw_play::SideTank {
        output,
        fluid: fluid.into(),
        amount,
        capacity: 4000,
    };
    w.tanks = vec![tank(false, "water", 2800), tank(true, "", 0)];
    let a = Adapter::new(&items, &w, "电解槽");
    assert!(a.spec().slots.is_empty());
    assert_eq!(a.spec().gauges.len(), 4);
    assert_eq!(a.gauge(2), (2800, 4000));
    assert_eq!(a.gauge(3), (0, 4000));
}

/// 一进一出的机器只摆两格；两种料的配方占着一种时，另一种一定放得进去。
#[test]
fn slots_follow_the_recipes_and_leave_room_for_what_is_missing() {
    let (items, _) = default_items().unwrap();
    let mut w = window(WindowState::Idle);
    w.recipes.truncate(1);
    assert_eq!(Adapter::new(&items, &w, "装配机").spec().slots.len(), 2);
    let ingot = items.id("iron_ingot").unwrap();
    w.recipes[0].inputs.push(("coal".into(), 1));
    w.inputs = vec![("iron_ingot".into(), items.max_stack(ingot) + 1)];
    let a = Adapter::new(&items, &w, "装配机");
    assert_eq!((a.cells.inputs, a.cells.outputs), (3, 1));
}

/// 进出料口没有配方：存货几种就画几格，超过九格整宽摆开。
#[test]
fn a_port_shows_every_stack_it_holds() {
    let (items, _) = default_items().unwrap();
    let mut w = window(WindowState::Idle);
    w.recipes.clear();
    let cells = |w: &MachineWindow| size::Cells::of(&items, w);
    w.outputs = vec![("iron_ingot".into(), 64 * 7)];
    assert_eq!((cells(&w).inputs, cells(&w).outputs), (4, 7));
    w.outputs = vec![("iron_ingot".into(), 64 * 14)];
    assert_eq!((cells(&w).inputs, cells(&w).outputs), (0, 14));
}

#[test]
fn moves_through_the_cursor_carry_the_hand_flag() {
    use crate::voxel_ui::machine::{KIND_INSERT, KIND_TAKE, KIND_WITHDRAW};
    use mw_items::{ItemId, ItemStack};
    use mw_play::CMD_HAND;
    let stack = |count| {
        Some(ItemStack {
            item: ItemId(3),
            count,
            data: Default::default(),
        })
    };
    // 右键输入格拿起一半：鼠标上多了两件。
    let half = Deltas {
        withdrawn: vec![(3, 2)],
        ..Default::default()
    };
    let got = half.commands(KIND_INSERT, None, stack(2));
    assert_eq!(got, vec![(KIND_WITHDRAW | CMD_HAND, 3, 2)]);
    // 拿着时右键放一个：从鼠标上走。
    let one = Deltas {
        put: vec![(3, 1)],
        ..Default::default()
    };
    let got = one.commands(KIND_INSERT, stack(2), stack(1));
    assert_eq!(got, vec![(KIND_INSERT | CMD_HAND, 3, 1)]);
    // Shift 点击取走：鼠标没变，照旧进背包。
    let quick = Deltas {
        took: vec![(3, 5)],
        ..Default::default()
    };
    let got = quick.commands(KIND_INSERT, None, None);
    assert_eq!(got, vec![(KIND_TAKE, 3, 5)]);
}

#[test]
fn shift_click_only_moves_ingredients_into_a_machine() {
    let (items, _) = default_items().unwrap();
    let a = Adapter::new(&items, &window(WindowState::Idle), "装配机");
    let ingot = items.id("iron_ingot").unwrap();
    let chest = items.id("chest").unwrap();
    assert!(a.quick_accepts(0, ingot));
    assert!(!a.quick_accepts(0, chest), "配方用不上的东西不自动塞进去");
    assert!(a.accepts(0, chest), "手动摆放不受限");
}

#[test]
fn chosen_recipe_drives_ghosts_and_narrows_quick_accepts() {
    let (items, _) = default_items().unwrap();
    let ingot = items.id("iron_ingot").unwrap();
    let coal = items.id("coal").unwrap();
    let mut w = window(WindowState::Idle);
    w.recipes = vec![
        RecipeRow {
            id: 7,
            inputs: vec![("iron_ingot".into(), 2), ("coal".into(), 1)],
            outputs: vec![("gear".into(), 1)],
            fluid_inputs: vec![],
            fluid_outputs: vec![],
        },
        RecipeRow {
            id: 8,
            inputs: vec![("chest".into(), 1)],
            outputs: vec![("gear".into(), 1)],
            fluid_inputs: vec![],
            fluid_outputs: vec![],
        },
    ];
    w.choice = Some(7);
    let chest = items.id("chest").unwrap();
    let mut a = Adapter::new(&items, &w, "装配机");
    assert_eq!(a.ghost(0), Some(ingot));
    assert_eq!(a.ghost(1), Some(coal));
    assert!(a.quick_accepts(0, ingot));
    assert!(!a.quick_accepts(0, chest), "另一条配方的料不自动塞入");

    a.choose_recipe(Some(8));
    assert_eq!(a.ghost(0), Some(chest));
    assert_eq!(a.ghost(1), None);
    assert!(a.quick_accepts(0, chest));
    assert!(!a.quick_accepts(0, ingot));

    // 第 0 格放进煤炭后，空格只提示仍缺的铁锭。
    w.inputs = vec![("coal".into(), 2)];
    let a = Adapter::new(&items, &w, "装配机");
    assert_eq!(a.ghost(0), None);
    assert_eq!(a.ghost(1), Some(ingot));

    // 纯流体配方：Shift 点击拒绝所有固体物品。
    w.recipes.push(RecipeRow {
        id: 9,
        inputs: vec![],
        outputs: vec![],
        fluid_inputs: vec![("water".into(), 100)],
        fluid_outputs: vec![],
    });
    w.choice = Some(9);
    let a = Adapter::new(&items, &w, "电解槽");
    assert!(!a.quick_accepts(0, ingot));
    assert_eq!(a.ghost(0), None);
}
