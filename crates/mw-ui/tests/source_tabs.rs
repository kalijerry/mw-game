//! 配方窗口的“获取方式”和“其他用途”页签。
use mw_items::source::Way;
use mw_items::{Inventory, StationBook};
use mw_ui::recipe_window::{Cell, RecipeWindow, Target};
use mw_ui::Data;
mod common;
use common::*;

#[test]
fn source_and_use_tabs_follow_recipes() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let id = |k: &str| w.items.id(k).unwrap();
    let mut book = StationBook::default();
    book.sources
        .add("gear", Way::Mine, &["iron_ingot"], "ui.source.mine");
    let inv = Inventory::new(36);
    let mut win = RecipeWindow::default();
    let item = id("gear");
    win.open(Target::Item { item, uses: false });
    let page = win.page(&d, &inv, &book).unwrap();
    assert_eq!(page.categories.last().unwrap(), "sources");

    let item = id("iron_ingot");
    win.open(Target::Item { item, uses: true });
    let page = win.page(&d, &inv, &book).unwrap();
    assert_eq!(page.categories.last().unwrap(), "other_uses");

    // 只有来历没有配方的物品也有内容。
    let empty = mw_items::RecipeRegistry::default();
    let d = Data {
        items: &w.items,
        recipes: &empty,
    };
    let page = win.page(&d, &inv, &book).unwrap();
    let card = &page.cards[0];
    assert!(card.note.is_some() && card.recipe.is_none());
    assert!(matches!(&card.outputs[0], Cell::Item { stack, .. } if stack.item == id("gear")));
}

#[test]
fn habitat_card_lists_heights_and_tool() {
    let w = world();
    let item = w.items.id("gear").unwrap();
    let mut book = StationBook::default();
    let habitat = mw_items::source::Habitat {
        place: "ui.habitat.place.outcrop".into(),
        heights: Some((1, 84)),
        peak: Some((9, 26)),
        biomes: Vec::new(),
        except: false,
        tool: None,
        amount: Some(2500),
    };
    book.sources.add_habitat("gear", "ui.source.world", habitat);
    // 没有配方时只剩来历页签。
    let empty = mw_items::RecipeRegistry::default();
    let d = Data {
        items: &w.items,
        recipes: &empty,
    };
    let mut win = RecipeWindow::default();
    win.open(Target::Item { item, uses: false });
    let page = win.page(&d, &Inventory::new(36), &book).unwrap();
    let lines = &page.cards.last().unwrap().details;
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(
        lines[1].contains("84") && lines[1].contains("26"),
        "{lines:?}"
    );
}
