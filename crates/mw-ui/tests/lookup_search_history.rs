//! 配方图鉴 S06 端到端验收测试：可合成实时筛选与缓存、排序、搜索历史、变体折叠、
//! 64 步双向查询历史、工位全配方跳转与 `Ctrl+O` 侧栏显隐恢复。

use mw_items::search::{CatalogSlot, CatalogSort, CraftableFilter};
use mw_items::{BookmarkStore, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry, StationBook};
use mw_ui::lookup_dock::{DockMode, DockView, LookupDock};
use mw_ui::recipe_window::{LookupHistory, Target, MAX_HISTORY};
use mw_ui::{Button, Data, DrawList, Key, Modifiers, Rect, Settings, Ui, UiAction, UiEvent};

const WIDE: (f32, f32) = (1100.0, 540.0);

fn catalog() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"iron_ore","name":"铁矿石","category":"material"},
            {"key":"iron_ingot","name":"铁锭","category":"material"},
            {"key":"iron_gear","name":"铁齿轮","category":"material"},
            {"key":"factory:motor","name":"马达","category":"device"},
            {"key":"brick_red","name":"红砖","category":"block"},
            {"key":"brick_blue","name":"蓝砖","category":"block"},
            {"key":"brick_green","name":"绿砖","category":"block"},
            {"key":"brick_yellow","name":"黄砖","category":"block"}
        ]}"#,
    )
    .expect("items");
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[
            {"id":"smelt_iron","station":"smelter","inputs":[["iron_ore",1]],"output":["iron_ingot",1],"time_ms":1000,"energy":10},
            {"id":"make_gear","station":"workbench","shapeless":["iron_ingot","iron_ingot"],"output":["iron_gear",1]},
            {"id":"make_motor","station":"workbench","shapeless":["iron_gear","iron_ingot"],"output":["factory:motor",1]},
            {"id":"make_brick","station":"workbench","shapeless":["iron_ore"],"output":["brick_red",1]}
        ]}"#,
    )
    .expect("recipes");
    (items, recipes)
}

fn view_of<'a>(d: &Data<'a>, p: &'a PlayerInv) -> DockView<'a> {
    DockView {
        items: d.items,
        recipes: d.recipes,
        inv: &p.inv,
    }
}

fn click_center(
    ui: &mut Ui,
    d: &Data,
    p: &mut PlayerInv,
    r: Rect,
    button: Button,
) -> Vec<UiAction> {
    let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    ui.event(&UiEvent::Move { x, y }, d, p, None);
    let press = UiEvent::Press {
        button,
        shift: false,
    };
    ui.event(&press, d, p, None)
}

#[test]
fn craftable_filter_sort_and_cache_reuse_in_lookup_dock() {
    let (items, recipes) = catalog();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.allow_all_stations();
    ui.open_inventory(true);

    let ore = items.id("iron_ore").unwrap();
    p.inv.set(0, Some(ItemStack::new(ore, 3)));
    let dock_rect = ui.dock_rect().unwrap();
    let (filter_btn, sort_btn) = LookupDock::toolbar_rects(dock_rect);

    click_center(&mut ui, &d, &mut p, filter_btn, Button::Left);
    assert_eq!(
        ui.dock_mut().craftable_filter(),
        CraftableFilter::DirectOnly
    );
    let direct: Vec<_> = ui
        .dock_mut()
        .slots(view_of(&d, &p), &[])
        .iter()
        .map(CatalogSlot::item_id)
        .collect();
    assert_eq!(direct.len(), 2);
    let c1 = ui.dock_mut().craft_recomputes();
    let _ = ui.dock_mut().slots(view_of(&d, &p), &[]);
    assert_eq!(ui.dock_mut().craft_recomputes(), c1, "背包未变须复用缓存");

    click_center(&mut ui, &d, &mut p, filter_btn, Button::Left);
    assert_eq!(ui.dock_mut().craftable_filter(), CraftableFilter::ChainOnly);
    let chain = ui.dock_mut().slots(view_of(&d, &p), &[]);
    assert!(chain
        .iter()
        .any(|s| s.item_id() == items.id("factory:motor").unwrap()));

    for want in [
        CatalogSort::Name,
        CatalogSort::Pack,
        CatalogSort::CraftableFirst,
        CatalogSort::Registry,
    ] {
        click_center(&mut ui, &d, &mut p, sort_btn, Button::Left);
        assert_eq!(ui.dock_mut().catalog_sort(), want);
    }
}

#[test]
fn variant_group_folding_click_expand_and_search_auto_expand() {
    let (items, recipes) = catalog();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);

    let dock_rect = ui.dock_rect().unwrap();
    let collapsed = ui.dock_mut().cells(dock_rect, view_of(&d, &p), &[]);
    let (brick_cell, _) = collapsed
        .iter()
        .find(|(_, s)| matches!(s, CatalogSlot::CollapsedGroup { group_key, count: 4, .. } if group_key == "brick"))
        .cloned()
        .expect("4 种颜色砖块应折叠为 1 组");
    assert_eq!(collapsed.len(), items.len() - 3);

    let badge = LookupDock::group_badge_rect(brick_cell);
    click_center(&mut ui, &d, &mut p, badge, Button::Left);
    assert!(ui.dock_mut().is_group_expanded("brick"));
    assert_eq!(ui.dock_mut().slots(view_of(&d, &p), &[]).len(), items.len());

    click_center(&mut ui, &d, &mut p, badge, Button::Left);
    assert!(!ui.dock_mut().is_group_expanded("brick"));
    assert_eq!(
        ui.dock_mut().slots(view_of(&d, &p), &[]).len(),
        items.len() - 3
    );

    let search_pt = Rect::new(dock_rect.x + 20.0, dock_rect.bottom() - 20.0, 20.0, 16.0);
    click_center(&mut ui, &d, &mut p, search_pt, Button::Left);
    for c in "brick".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    assert_eq!(ui.dock_mut().slots(view_of(&d, &p), &[]).len(), 4);
}

#[test]
fn search_history_up_down_dropdown_delete_and_persistence() {
    let (items, recipes) = catalog();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let dock_rect = ui.dock_rect().unwrap();
    let search_box = Rect::new(dock_rect.x + 12.0, dock_rect.bottom() - 20.0, 40.0, 16.0);

    for q in ["iron", "@factory", "iron"] {
        click_center(&mut ui, &d, &mut p, search_box, Button::Left);
        while !ui.dock_mut().query().is_empty() {
            ui.event(&UiEvent::Key(Key::Backspace), &d, &mut p, None);
        }
        for c in q.chars() {
            ui.event(&UiEvent::Char(c), &d, &mut p, None);
        }
        let acts = ui.event(&UiEvent::Key(Key::Enter), &d, &mut p, None);
        assert!(acts.contains(&UiAction::BookmarksChanged));
    }
    assert_eq!(ui.bookmarks().search_history, vec!["iron", "@factory"]);
    let restored = BookmarkStore::from_json(&ui.bookmarks().to_json()).expect("roundtrip");
    assert_eq!(restored.search_history, vec!["iron", "@factory"]);

    click_center(&mut ui, &d, &mut p, search_box, Button::Left);
    while !ui.dock_mut().query().is_empty() {
        ui.event(&UiEvent::Key(Key::Backspace), &d, &mut p, None);
    }
    ui.event(&UiEvent::Char('z'), &d, &mut p, None);
    ui.event(&UiEvent::Key(Key::Up), &d, &mut p, None);
    assert_eq!(ui.dock_mut().query(), "iron");
    ui.event(&UiEvent::Key(Key::Up), &d, &mut p, None);
    assert_eq!(ui.dock_mut().query(), "@factory");
    ui.event(&UiEvent::Key(Key::Down), &d, &mut p, None);
    assert_eq!(ui.dock_mut().query(), "iron");
    ui.event(&UiEvent::Key(Key::Down), &d, &mut p, None);
    assert_eq!(ui.dock_mut().query(), "z");

    let hist_btn = LookupDock::history_button(dock_rect);
    click_center(&mut ui, &d, &mut p, hist_btn, Button::Left);
    assert!(ui.dock_mut().history_open());
    let first_row = Rect::new(dock_rect.x + 8.0, dock_rect.bottom() - 90.0, 80.0, 16.0);
    let acts = click_center(&mut ui, &d, &mut p, first_row, Button::Right);
    assert!(acts.contains(&UiAction::BookmarksChanged));
    assert_eq!(ui.bookmarks().search_history, vec!["@factory"]);
}

#[test]
fn lookup_history_64_cap_branch_truncation_station_recipes_and_ctrl_o_overlay() {
    let mut hist = LookupHistory::default();
    for i in 0..=MAX_HISTORY + 5 {
        hist.push(i);
    }
    assert_eq!(hist.depths(), (MAX_HISTORY, 0));
    assert!(hist.go_back());
    assert_eq!(hist.current(), Some(&(MAX_HISTORY + 4)));
    assert_eq!(hist.depths(), (MAX_HISTORY - 1, 1));
    assert!(hist.go_forward());
    assert_eq!(hist.current(), Some(&(MAX_HISTORY + 5)));
    assert!(hist.go_back());
    hist.push(999);
    assert!(!hist.can_go_forward(), "新跳转必须截断前进分支");

    let (items, recipes) = catalog();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.allow_all_stations();
    ui.open_inventory(true);

    let gear = items.id("iron_gear").unwrap();
    ui.dock_mut().show(gear, DockMode::HowToMake);
    let win_area = ui.layout_3col().unwrap().recipe_area;
    let book = StationBook::default();
    let page = ui.dock_mut().window.page(&d, &p.inv, &book).unwrap();
    let (_, _, title_strip) = ui.dock_mut().window.header_rects(win_area, &page);
    click_center(&mut ui, &d, &mut p, title_strip, Button::Left);
    let station_target = Target::Station {
        station: "crafting".into(),
    };
    assert_eq!(ui.dock_mut().window.target(), Some(&station_target));
    let station_page = ui.dock_mut().window.page(&d, &p.inv, &book).unwrap();
    assert!(
        station_page.pages >= 2,
        "工作台 3 条配方按每页 2 张应分页展示"
    );

    ui.event(&UiEvent::Key(Key::Backspace), &d, &mut p, None);
    let gear_target = Target::Item {
        item: gear,
        uses: false,
    };
    assert_eq!(ui.dock_mut().window.target(), Some(&gear_target));
    assert!(ui.dock_mut().window.can_go_forward());
    let shift_bs = UiEvent::KeyMod {
        key: Key::Backspace,
        mods: Modifiers::shift_only(true),
    };
    ui.event(&shift_bs, &d, &mut p, None);
    assert_eq!(ui.dock_mut().window.target(), Some(&station_target));

    ui.event(&UiEvent::Key(Key::ToggleRecipeOverlay), &d, &mut p, None);
    assert!(ui.overlay_hidden());
    assert!(ui.dock_rect().is_none());
    assert!(ui.rail_rect().is_none());
    let restore = ui.overlay_toggle_rect().expect("隐藏态应显示边缘恢复按钮");
    ui.draw_screen(&d, &p, None, &mut DrawList::default());

    ui.event(&UiEvent::Key(Key::ToggleRecipeOverlay), &d, &mut p, None);
    assert!(!ui.overlay_hidden());
    assert!(ui.dock_rect().is_some());
    assert!(ui.rail_rect().is_some());

    ui.event(&UiEvent::Key(Key::ToggleRecipeOverlay), &d, &mut p, None);
    assert!(ui.overlay_hidden());
    click_center(&mut ui, &d, &mut p, restore, Button::Left);
    assert!(!ui.overlay_hidden());
    assert!(ui.dock_rect().is_some());
    assert!(ui.rail_rect().is_some());
}
