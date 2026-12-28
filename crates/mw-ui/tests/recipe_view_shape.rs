//! 全屏配方查询页按摆放位置显示合成配方：按键打开、打字搜索、鼠标点物品。
use mw_items::{ItemId, PlayerInv, RecipeRegistry};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Rect, Screen, Settings, Ui, UiEvent};

mod common;
use common::*;

/// 按一下查询键，搜 `key`，点开它，返回页面右侧画出的物品格。
fn look_up(recipes: &str, key: &str) -> (World, Vec<(Rect, ItemId)>) {
    let mut w = world();
    w.recipes = RecipeRegistry::from_json(&w.items, recipes).unwrap();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.register_stations(["press"]);
    ui.event(&UiEvent::Key(Key::Recipes), &d, &mut p, None);
    for c in key.chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let items = |ui: &mut Ui, p: &PlayerInv| {
        let mut list = DrawList::default();
        ui.draw(&d, p, None, &mut list);
        list.cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Item { rect, item, .. } => Some((*rect, *item)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let target = w.items.id(key).unwrap();
    let found = items(&mut ui, &p).into_iter().find(|(_, i)| *i == target);
    goto(&mut ui, &d, &mut p, found.expect("搜索结果里应有它").0);
    press(&mut ui, &d, &mut p, Button::Left, false);
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, &d, &mut p, None);
    let Screen::Recipes(s) = &ui.screen else {
        panic!("应停在配方查询页")
    };
    assert_eq!(s.selected, Some(target));
    let drawn = items(&mut ui, &p);
    // 左侧搜索结果只剩点中的这类物品，卡片从它右边排起；卡片里不含页头的工位图标。
    let step = mw_ui::theme::SLOT_SIZE + mw_ui::theme::SLOT_GAP;
    let left = drawn[0].0.x + 6.0 * step;
    let cells = drawn
        .into_iter()
        .filter(|(r, _)| r.x > left && r.w > 16.0)
        .collect();
    (w, cells)
}

/// 各物品相对第一格的列、行。
fn places(cells: &[(Rect, ItemId)]) -> Vec<(u32, u32, ItemId)> {
    let min = |f: fn(&Rect) -> f32| cells.iter().map(|(r, _)| f(r)).fold(f32::MAX, f32::min);
    let (x, y) = (min(|r| r.x), min(|r| r.y));
    let step = mw_ui::theme::SLOT_SIZE + mw_ui::theme::SLOT_GAP;
    cells
        .iter()
        .map(|(r, i)| {
            let col = ((r.x - x) / step).round() as u32;
            (col, ((r.y - y) / step).round() as u32, *i)
        })
        .collect()
}

#[test]
fn crafting_recipe_shows_every_cell_in_place() {
    let (w, cells) = look_up(
        r#"{"recipes":[{"id":"t","station":"workbench","shape":["I I"," P ","III"],
            "key":{"I":"iron_ingot","P":"plank"},"output":{"item":"gear","count":1}}]}"#,
        "gear",
    );
    let (iron, plank) = (
        w.items.id("iron_ingot").unwrap(),
        w.items.id("plank").unwrap(),
    );
    let got = places(&cells);
    // 最后一件是成品，对着中间一行。
    let (out, grid) = got.split_last().unwrap();
    assert_eq!((out.1, out.2), (1, w.items.id("gear").unwrap()));
    assert_eq!(
        grid,
        [
            (0, 0, iron),
            (2, 0, iron),
            (1, 1, plank),
            (0, 2, iron),
            (1, 2, iron),
            (2, 2, iron),
        ]
    );
}

#[test]
fn machine_recipe_still_lists_inputs_with_counts() {
    let (w, cells) = look_up(
        r#"{"recipes":[{"id":"t","station":"press","inputs":[{"item":"iron_ingot","count":3}],
            "time_ms":1000,"energy":10,"output":{"item":"gear","count":1}}]}"#,
        "gear",
    );
    let iron = w.items.id("iron_ingot").unwrap();
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[0].1, iron);
}
