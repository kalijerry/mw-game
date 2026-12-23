//! 库网终端 `+` / `Shift+` 填料、联合料池缺料高亮、终端连锁合成与 BOM 工单一键派发 UI 集成测试。

use mw_items::{
    BookmarkEntry, BookmarkStore, GroupMode, ItemRegistry, ItemStack, Kind, PlayerInv, Recipe,
    RecipeGroup, RecipeRegistry,
};
use mw_ui::input::{Button, Modifiers, UiEvent};
use mw_ui::inventory_screen::fill::FillState;
use mw_ui::{
    Data, DispatchRow, DispatchTargetPreview, DrawList, Screen, Settings, Ui, UiAction,
    VaultDispatchPreview, VaultRow,
};

fn fixture() -> (ItemRegistry, RecipeRegistry) {
    let json = r#"{"items":[
        {"key":"iron_ore","name":"Iron Ore","category":"material"},
        {"key":"iron_ingot","name":"Iron Ingot","category":"material"},
        {"key":"iron_plate","name":"Iron Plate","category":"material"},
        {"key":"log","name":"Log","category":"material"},
        {"key":"plank","name":"Plank","category":"material"},
        {"key":"stick","name":"Stick","category":"material"},
        {"key":"chassis","name":"Chassis","category":"device"}
    ]}"#;
    let items = ItemRegistry::from_json(json).unwrap();
    let id = |k: &str| items.id(k).unwrap();
    let mut recipes = RecipeRegistry::default();
    let add = |reg: &mut RecipeRegistry, id_s: &str, st: &str, kind: Kind, out: (&str, u32)| {
        reg.add(Recipe {
            id: id_s.into(),
            station: st.into(),
            kind,
            output: ItemStack::new(id(out.0), out.1),
        })
        .unwrap();
    };
    add(
        &mut recipes,
        "smelt_iron",
        "smelter",
        Kind::Process {
            inputs: vec![ItemStack::new(id("iron_ore"), 1)],
            time_ms: 1000,
            energy: 10,
        },
        ("iron_ingot", 1),
    );
    add(
        &mut recipes,
        "press_plate",
        "stamping",
        Kind::Process {
            inputs: vec![ItemStack::new(id("iron_ingot"), 1)],
            time_ms: 800,
            energy: 20,
        },
        ("iron_plate", 1),
    );
    add(
        &mut recipes,
        "hand_plank",
        "hand",
        Kind::Shapeless(vec![id("log")]),
        ("plank", 2),
    );
    add(
        &mut recipes,
        "hand_stick",
        "hand",
        Kind::Shaped {
            w: 1,
            h: 2,
            cells: vec![Some(id("plank")), Some(id("plank"))],
        },
        ("stick", 4),
    );
    add(
        &mut recipes,
        "craft_chassis",
        "workbench",
        Kind::Shapeless(vec![
            id("plank"),
            id("plank"),
            id("iron_plate"),
            id("iron_plate"),
            id("iron_ingot"),
        ]),
        ("chassis", 1),
    );
    (items, recipes)
}

#[test]
fn vault_plus_fill_aggregates_vault_and_bag_and_sets_ghost_deficits() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let plank = items.id("plank").unwrap();
    let stick_r = recipes.get("hand_stick").unwrap();

    // 库网只有 1 块木板，玩家背包有 1 块木板：合计 2 块，刚好满足 1 批木棍！
    let mut ui = Ui::new((1400.0, 820.0), Settings::default());
    ui.open_vault(
        vec![VaultRow {
            key: plank.0,
            fluid: false,
            name: "Plank".into(),
            count: 1,
            craftable: false,
        }],
        36,
    );
    let mut player = PlayerInv::new();
    player.inv.set(0, Some(ItemStack::new(plank, 1)));

    let Screen::Vault(v) = &mut ui.screen else {
        panic!("expected vault screen");
    };
    let preview = v.fill_preview(&data, &player, stick_r).unwrap();
    assert_eq!(preview.state, FillState::Ready);
    assert_eq!(preview.batches, 1);
    assert!(preview.slot_deficits.is_empty());

    // Shift+点击填入合成区：产出 VaultPattern 且无缺料虚影。
    let actions = v.fill_recipe(&data, &player, stick_r, mw_ui::action::FillMode::MaxBatch);
    assert!(matches!(actions.as_slice(), [UiAction::VaultPattern(_)]));
    assert!(v.fill_deficits().is_empty());
    assert_eq!(v.pattern()[0], Some(plank.0));
    assert_eq!(v.pattern()[3], Some(plank.0));

    // 清空背包后只剩库网 1 块木板：悬停预览应标为 Partial 并精确报出缺料槽位 (have=1, need=2)。
    player.inv.set(0, None);
    let short_preview = v.fill_preview(&data, &player, stick_r).unwrap();
    assert_eq!(short_preview.state, FillState::Partial);
    assert_eq!(short_preview.batches, 0);
    assert_eq!(short_preview.slot_deficits.len(), 2);
    assert_eq!(short_preview.slot_deficits[0].have, 1);
    assert_eq!(short_preview.slot_deficits[0].need, 2);

    // 点击缺料配方 `+`：仍填入虚影摆放并记录缺料槽位，便于缺料高亮与悬停提示。
    let actions = v.fill_recipe(&data, &player, stick_r, mw_ui::action::FillMode::Once);
    assert!(matches!(actions.as_slice(), [UiAction::VaultPattern(_)]));
    assert_eq!(v.fill_deficits().len(), 2);
    let mut draw = DrawList::default();
    v.draw(&items, &player, &mut draw);
    assert!(!draw.cmds.is_empty());
}

#[test]
fn vault_screen_bom_dispatch_button_plans_and_confirms_orders_or_local_chain() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let plate = items.id("iron_plate").unwrap();
    let ingot = items.id("iron_ingot").unwrap();
    let ore = items.id("iron_ore").unwrap();
    let log = items.id("log").unwrap();

    let mut ui = Ui::new((1400.0, 820.0), Settings::default());
    ui.enable_recipes();
    // 库网已登记 iron_plate 与 iron_ingot 蓝图，且持有 20 铁矿与 0 成品。
    ui.open_vault(
        vec![
            VaultRow {
                key: ore.0,
                fluid: false,
                name: "Iron Ore".into(),
                count: 20,
                craftable: false,
            },
            VaultRow {
                key: plate.0,
                fluid: false,
                name: "Iron Plate".into(),
                count: 0,
                craftable: true,
            },
            VaultRow {
                key: ingot.0,
                fluid: false,
                name: "Iron Ingot".into(),
                count: 0,
                craftable: true,
            },
        ],
        36,
    );
    let mut store = BookmarkStore::default();
    let mut group = RecipeGroup::new("g1", "Chassis", GroupMode::ChainMode);
    group.entries.push(BookmarkEntry::PinnedItem {
        item_key: "chassis".into(),
        target_count: 1,
    });
    store.groups.push(group);
    ui.set_bookmarks(store);

    let mut player = PlayerInv::new();
    player.inv.set(0, Some(ItemStack::new(log, 4)));

    // 触发一帧 Tick 同步可派单摘要，验证左侧「派单」按钮已就绪并能触发 VaultOrderDispatchPlan。
    let _ = ui.event(&UiEvent::Tick { dt: 0.016 }, &data, &mut player, None);
    let btn = match &ui.screen {
        Screen::Vault(v) => {
            let plan = v.dispatch_plan().expect("dispatch plan synced");
            assert_eq!(plan.order_targets.len(), 2);
            assert_eq!(plan.local_table_steps.len(), 2);
            v.dispatch_rect()
        }
        _ => panic!("expected vault"),
    };
    let click = |ui: &mut Ui, player: &mut PlayerInv, x: f32, y: f32| {
        let _ = ui.event(&UiEvent::Move { x, y }, &data, player, None);
        ui.event(
            &UiEvent::PressMod {
                button: Button::Left,
                mods: Modifiers::NONE,
            },
            &data,
            player,
            None,
        )
    };
    let shift = ui.layout_3col().map_or(0.0, |l| l.center_shift);
    let acts = click(
        &mut ui,
        &mut player,
        btn.x + shift + btn.w * 0.5,
        btn.y + btn.h * 0.5,
    );
    let (targets, local_steps) = match acts.as_slice() {
        [UiAction::VaultOrderDispatchPlan {
            targets,
            local_steps,
            ..
        }] => (targets.clone(), local_steps.clone()),
        other => panic!("expected VaultOrderDispatchPlan, got {other:?}"),
    };
    assert_eq!((targets.len(), local_steps.len()), (2, 2));

    // 宿主返回 mw-vault::plan::expand 预演后，弹窗打开；点击确认应产出 VaultOrderDispatchConfirm。
    ui.set_vault_dispatch_preview(Some(VaultDispatchPreview {
        targets: vec![DispatchTargetPreview {
            item_key: "iron_plate".into(),
            item: plate.0,
            qty: 2,
            ready: true,
            rows: vec![DispatchRow {
                item: ore.0,
                used: 2,
                missing: 0,
                made: 0,
            }],
        }],
        local_steps: local_steps.clone(),
        missing_patterns: Vec::new(),
    }));
    let (confirm_rect, local_rect, _) = match &ui.screen {
        Screen::Vault(v) => v.dispatch_modal_buttons().expect("modal open"),
        _ => panic!("expected vault"),
    };
    let confirm_acts = click(
        &mut ui,
        &mut player,
        confirm_rect.x + shift + confirm_rect.w * 0.5,
        confirm_rect.y + confirm_rect.h * 0.5,
    );
    assert_eq!(
        confirm_acts,
        vec![UiAction::VaultOrderDispatchConfirm {
            targets: vec![("iron_plate".into(), 2)],
        }]
    );

    // 再次打开预演弹窗并点击「立即本地合成工作台段」，应产出 VaultChainCraft。
    ui.set_vault_dispatch_preview(Some(VaultDispatchPreview {
        targets: vec![],
        local_steps: local_steps.clone(),
        missing_patterns: vec![],
    }));
    let lr = local_rect.expect("local craft shortcut present");
    let local_acts = click(
        &mut ui,
        &mut player,
        lr.x + shift + lr.w * 0.5,
        lr.y + lr.h * 0.5,
    );
    assert_eq!(
        local_acts,
        vec![UiAction::VaultChainCraft {
            steps: local_steps,
            pull_player: true,
        }]
    );
}
