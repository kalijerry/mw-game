//! 配方图鉴 S04 界面单测：悬停 `+` 红框缺料与 `have/need` 提示、`GhostRecipe` 虚影生成与消退、
//! 修饰键模式路由与非空光标零丢物保护。

use mw_items::fill_plan::FillMode;
use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_ui::action::UiAction;
use mw_ui::input::{Button, Modifiers, UiEvent};
use mw_ui::inventory_screen::fill::FillState;
use mw_ui::theme::WARN;
use mw_ui::{Data, DrawCmd, DrawList, Screen, Settings, Ui};

fn fixture() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{
            "items": [
                {"key": "log", "name": "原木", "category": "block", "max_stack": 64},
                {"key": "plank", "name": "木板", "category": "block", "max_stack": 64},
                {"key": "stick", "name": "木棍", "category": "material", "max_stack": 64},
                {"key": "workbench", "name": "工作台", "category": "device", "max_stack": 64}
            ]
        }"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{
            "recipes": [
                {
                    "id": "make_plank",
                    "station": "hand",
                    "shapeless": ["log"],
                    "output": {"item": "plank", "count": 4}
                },
                {
                    "id": "make_bench",
                    "station": "hand",
                    "shape": ["PP", "PP"],
                    "key": {"P": "plank"},
                    "output": {"item": "workbench", "count": 1}
                }
            ]
        }"#,
    )
    .unwrap();
    (items, recipes)
}

fn find_plus_pos(ui: &mut Ui, data: &Data, player: &PlayerInv) -> (f32, f32) {
    let dock = ui.dock_rect().unwrap();
    for y in (80..540).step_by(6) {
        for x in (40..dock.x as i32).step_by(6) {
            let mut p = player.clone();
            ui.event(
                &UiEvent::Move {
                    x: x as f32,
                    y: y as f32,
                },
                data,
                &mut p,
                None,
            );
            let mut list = DrawList::default();
            ui.draw_screen(data, &p, None, &mut list);
            if list
                .texts()
                .any(|t| t.contains("Shift 最大批") || t.starts_with("摆进合成格"))
            {
                return (x as f32, y as f32);
            }
        }
    }
    panic!("plus button not found in recipe window");
}

#[test]
fn hover_plus_highlights_missing_slots_and_lists_have_need() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let log = items.id("log").unwrap();
    let plank = items.id("plank").unwrap();
    let bench = items.id("workbench").unwrap();

    // 背包只有 1 块木板（需 4 块），另有一根原木（说明木板可连锁合成）。
    let mut player = PlayerInv::new();
    player.inv.set(9, Some(ItemStack::new(plank, 1)));
    player.inv.set(10, Some(ItemStack::new(log, 1)));

    let mut ui = Ui::new((1100.0, 560.0), Settings::default());
    ui.enable_recipes();
    ui.open_inventory(false);
    ui.dock_mut()
        .show(bench, mw_ui::lookup_dock::DockMode::HowToMake);

    let plus = find_plus_pos(&mut ui, &data, &player);
    ui.event(
        &UiEvent::Move {
            x: plus.0,
            y: plus.1,
        },
        &data,
        &mut player,
        None,
    );
    let mut list = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut list);

    // 缺失槽位在配方卡片内绘制红色高亮框（WARN 边框线宽 2.0）。
    let red_frames = list
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                DrawCmd::Frame { color, width, .. }
                    if *color == WARN && (*width - 2.0).abs() < 0.01
            )
        })
        .count();
    assert_eq!(red_frames, 3, "应标红 3 个缺失的木板槽位");

    // 提示框列出精确的 `1 / 4` 并标注可由当前原料合成。
    let texts: Vec<&str> = list.texts().collect();
    assert!(
        texts.iter().any(|t| t.contains("1 / 4")),
        "missing have/need tooltip in {texts:?}"
    );
}

#[test]
fn clicking_missing_recipe_shows_ghost_that_clears_on_real_items_and_preserves_cursor() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let plank = items.id("plank").unwrap();
    let stick = items.id("stick").unwrap();
    let bench = items.id("workbench").unwrap();

    // 背包只有 1 块木板，光标拿着 5 根木棍（不可丢失或阻塞填料）。
    let mut player = PlayerInv::new();
    player.inv.set(9, Some(ItemStack::new(plank, 1)));
    player.cursor.0 = Some(ItemStack::new(stick, 5));

    let mut ui = Ui::new((1100.0, 560.0), Settings::default());
    ui.enable_recipes();
    ui.open_inventory(false);
    ui.dock_mut()
        .show(bench, mw_ui::lookup_dock::DockMode::HowToMake);
    let plus = find_plus_pos(&mut ui, &data, &player);
    ui.event(
        &UiEvent::Move {
            x: plus.0,
            y: plus.1,
        },
        &data,
        &mut player,
        None,
    );

    // Alt+点击触发部分填料：产出 FillRecipe(Partial)、保留光标物品并激活 GhostRecipe。
    let alt_click = UiEvent::press(
        Button::Left,
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    let actions = ui.event(&alt_click, &data, &mut player, None);
    assert_eq!(
        actions,
        vec![UiAction::FillRecipe {
            recipe_id: "make_bench".into(),
            dim: 2,
            mode: FillMode::Partial,
        }]
    );
    assert_eq!(player.cursor.0, Some(ItemStack::new(stick, 5)));

    let Screen::Inventory(inv_screen) = &ui.screen else {
        panic!("expected inventory screen");
    };
    let ghost = inv_screen.ghost_recipe().expect("ghost should be active");
    assert_eq!(ghost.recipe_id, "make_bench");
    assert!(ghost.has_slots());
    assert_eq!(
        inv_screen
            .fill_preview(&data, &player, recipes.get("make_bench").unwrap())
            .unwrap()
            .state,
        FillState::Partial
    );

    // 放入真物品覆盖所有虚影槽位并触发界面事件后，GhostRecipe 自动消退。
    for slot in [0, 1, 3, 4] {
        player.grid.set(slot, Some(ItemStack::new(plank, 1)));
    }
    ui.event(
        &UiEvent::Move { x: 10.0, y: 10.0 },
        &data,
        &mut player,
        None,
    );
    let Screen::Inventory(inv_screen) = &ui.screen else {
        panic!("expected inventory screen");
    };
    assert!(
        inv_screen.ghost_recipe().is_none(),
        "放入真物品后虚影应自动消退"
    );
}

#[test]
fn modifier_clicks_route_once_max_batch_and_top_up_modes() {
    let (items, recipes) = fixture();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let plank = items.id("plank").unwrap();
    let bench = items.id("workbench").unwrap();

    for (mods, expected) in [
        (Modifiers::NONE, FillMode::Once),
        (Modifiers::shift_only(true), FillMode::MaxBatch),
        (
            Modifiers {
                shift: true,
                ctrl: true,
                alt: false,
            },
            FillMode::TopUpMissing,
        ),
    ] {
        let mut player = PlayerInv::new();
        player.inv.set(9, Some(ItemStack::new(plank, 12)));
        let mut ui = Ui::new((1100.0, 560.0), Settings::default());
        ui.enable_recipes();
        ui.open_inventory(false);
        ui.dock_mut()
            .show(bench, mw_ui::lookup_dock::DockMode::HowToMake);
        let plus = find_plus_pos(&mut ui, &data, &player);
        ui.event(
            &UiEvent::Move {
                x: plus.0,
                y: plus.1,
            },
            &data,
            &mut player,
            None,
        );
        let actions = ui.event(
            &UiEvent::press(Button::Left, mods),
            &data,
            &mut player,
            None,
        );
        assert_eq!(
            actions,
            vec![UiAction::FillRecipe {
                recipe_id: "make_bench".into(),
                dim: 2,
                mode: expected,
            }]
        );
    }
}
