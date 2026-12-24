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
