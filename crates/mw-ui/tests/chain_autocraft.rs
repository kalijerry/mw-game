//! 配方图鉴 S05 界面集成测试：左栏 BOM 联动（Ctrl+Shift+A 自动展开、色带悬停 BOM + Shift 缺口对比、
//! ⛓ 徽章点亮）、Shift+C 与按钮触发 `UiAction::ChainCraft` 及空位不足/需工作台拒绝反馈。

use mw_items::{BookmarkEntry, GroupMode, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_ui::bookmark_rail::{entry_badge, group_badge, CraftabilityBadge};
use mw_ui::{
    Button, Data, DrawCmd, DrawList, Key, Modifiers, Settings, Ui, UiAction, UiEvent, UiSound,
};

fn fixture() -> (ItemRegistry, RecipeRegistry) {
    let items_json = r#"{"items":[
        {"key":"log","name":"原木","category":"material","max_stack":64},
        {"key":"plank","name":"木板","category":"material","max_stack":64},
        {"key":"stick","name":"木棍","category":"material","max_stack":64},
        {"key":"workbench","name":"工作台","category":"block","max_stack":64},
        {"key":"frame","name":"大型框架","category":"block","max_stack":64},
        {"key":"stone","name":"石头","category":"block","max_stack":64}
    ]}"#;
    let recipes_json = r#"{"recipes":[
        {"id":"r_plank","station":"hand","shapeless":["log"],"output":{"item":"plank","count":4}},
        {"id":"r_stick","station":"hand","shape":["p","p"],"key":{"p":"plank"},"output":{"item":"stick","count":4}},
        {"id":"r_bench","station":"hand","shape":["pp","pp"],"key":{"p":"plank"},"output":{"item":"workbench","count":1}},
        {"id":"r_frame","station":"workbench","shape":["ppp","psp","ppp"],"key":{"p":"plank","s":"stick"},"output":{"item":"frame","count":1}}
    ]}"#;
    let items = ItemRegistry::from_json(items_json).unwrap();
    let recipes = RecipeRegistry::from_json(&items, recipes_json).unwrap();
    (items, recipes)
}

fn new_ui(bench: bool) -> Ui {
    let mut ui = Ui::new((1600.0, 900.0), Settings::default());
    ui.enable_recipes();
    ui.open_inventory(bench);
    ui
}

#[test]
fn ctrl_shift_a_expands_chain_group_lights_chain_badge_and_renders_bom_tooltip() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut ui = new_ui(true);
    let mut player = PlayerInv::new();
    // 仅带原木，无现成木板与木棍 → frame 与 stick 均应点亮 ⛓（ChainCraftable）
    player
        .inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 4)));
    // 打开 frame 的配方窗并按 Ctrl+Shift+A 展开完整 ChainMode 工艺链组
    ui.dock_mut().show(
        items.id("frame").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    let actions = ui.event(
        &UiEvent::Key(Key::BookmarkSaveChain),
        &data,
        &mut player,
        None,
    );
    assert!(actions.contains(&UiAction::BookmarksChanged));
    let group = ui
        .bookmarks()
        .groups
        .iter()
        .find(|g| g.mode == GroupMode::ChainMode)
        .expect("ChainMode group created");
    let ids: Vec<&str> = group
        .entries
        .iter()
        .filter_map(|e| match e {
            BookmarkEntry::SavedRecipe { recipe_id, .. } => Some(recipe_id.as_str()),
            _ => None,
        })
        .collect();
    assert!(ids.contains(&"r_frame"));
    assert!(ids.contains(&"r_stick"));
    assert!(ids.contains(&"r_plank"));

    // 校验三态徽章点亮 ⛓（ChainCraftable）
    assert_eq!(
        group_badge(group, &data, &player.inv),
        Some(CraftabilityBadge::ChainCraftable)
    );
    assert_eq!(
        entry_badge(&group.entries[0], &data, &player.inv, 1),
        Some(CraftabilityBadge::ChainCraftable)
    );

    // 悬停 ChainMode 分组色带渲染扁平原料总表，按住 Shift 切至实时缺口对比
    let rail = ui.rail_rect().unwrap();
    // 移至第一个分组色带位置（header 下方、左边缘 STRIP_W 内）
    let strip_x = rail.x + 6.0;
    let strip_y = rail.y + 42.0;
    ui.event(
        &UiEvent::Move {
            x: strip_x,
            y: strip_y,
        },
        &data,
        &mut player,
        None,
    );
    let mut out_plain = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut out_plain);
    let texts_plain: Vec<&str> = out_plain
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts_plain
        .iter()
        .any(|t| t.contains("BOM") || t.contains("原木") || t.contains("log")));

    ui.rail_mut().set_shift_held(true);
    let mut out_shift = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut out_shift);
    let texts_shift: Vec<&str> = out_shift
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_ne!(texts_plain, texts_shift);
}

#[test]
fn shift_c_triggers_chain_craft_and_reports_refusal_on_tight_space_or_hand_tier() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut ui = new_ui(true);
    let mut player = PlayerInv::new();
    player
        .inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 4)));
    ui.dock_mut().show(
        items.id("frame").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    // 在配方窗打开状态下按 Shift+C 触发一键连锁合成
    let actions = ui.event(
        &UiEvent::KeyMod {
            key: Key::ChainAutoCraft,
            mods: Modifiers::shift_only(true),
        },
        &data,
        &mut player,
        None,
    );
    let spec = actions
        .iter()
        .find_map(|a| match a {
            UiAction::ChainCraft(s) => Some(s),
            _ => None,
        })
        .expect("should emit UiAction::ChainCraft");
    assert_eq!(spec.dim, 3);
    let step_ids: Vec<&str> = spec.steps.iter().map(|s| s.recipe_id.as_str()).collect();
    assert_eq!(step_ids, vec!["r_plank", "r_stick", "r_frame"]);

    // 随身 2×2 下请求 3×3 工作台配方 → 拒绝并播放 Denied + 显示本地化拒绝横幅
    let mut hand_ui = new_ui(false);
    hand_ui.dock_mut().show(
        items.id("frame").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    let denied = hand_ui.event(&UiEvent::Key(Key::ChainAutoCraft), &data, &mut player, None);
    assert!(denied.is_empty());
    assert!(hand_ui.take_sounds().contains(&UiSound::Denied));
    assert!(hand_ui.rail_mut().notice().is_some());

    // 背包全满无空位 → 拒绝并给出空位不足提示
    let mut full_player = PlayerInv::new();
    let stone = items.id("stone").unwrap();
    for i in 0..full_player.inv.len() {
        full_player.inv.set(i, Some(ItemStack::new(stone, 64)));
    }
    full_player
        .inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 8)));
    let mut full_ui = new_ui(true);
    full_ui.dock_mut().show(
        items.id("frame").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    let _ = full_ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &data,
        &mut full_player,
        None,
    );
    full_ui.dock_mut().show(
        items.id("frame").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    let rej = full_ui.event(
        &UiEvent::Key(Key::ChainAutoCraft),
        &data,
        &mut full_player,
        None,
    );
    assert!(rej.is_empty());
    assert!(full_ui.take_sounds().contains(&UiSound::Denied));
    let msg = full_ui.rail_mut().notice().expect("space error notice");
    assert!(msg.contains("空位") || msg.contains("slot"));
}
