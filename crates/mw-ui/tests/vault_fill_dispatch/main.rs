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
mod vault_screen_bom_dispatch_button_plans_and_confirms_orders_or_local_chain_ops;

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
