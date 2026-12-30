//! Recovery button, history and scope in the recipe window.

use mw_items::{Inventory, ItemRegistry, RecipeRegistry, StationBook};

use super::layout::layout;
use super::{Hit, RecipeWindow, Target};
use crate::{Data, Rect};

const ITEMS: &str = r#"{"items":[
    {"key":"tailings","name":"Tailings","category":"material"},
    {"key":"iron_dust","name":"Iron Dust","category":"material"},
    {"key":"powder_iron","name":"Iron Powder","category":"material"}
]}"#;

const RECIPES: &str = r#"{"recipes":[
    {"id":"shardm_ore_separate_iron","station":"separator_t3","time_ms":5000,"energy":10,
     "inputs":[{"item":"tailings","count":4}],"output":{"item":"iron_dust","count":1}},
    {"id":"shardm_ore_wash_iron","station":"washer_t1","time_ms":3000,"energy":10,
     "inputs":[{"item":"iron_dust","count":3}],"output":{"item":"powder_iron","count":2}}
]}"#;

#[test]
fn click_opens_recovery_and_history_restores_the_page() {
    let items = ItemRegistry::from_json(ITEMS).unwrap();
    let recipes = RecipeRegistry::from_json(&items, RECIPES).unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let book = StationBook::default();
    let inv = Inventory::new(9);
    let mut win = RecipeWindow::default();
    let item = items.id("tailings").unwrap();
    let origin = Target::Item { item, uses: false };
    win.open(origin.clone());

    let area = Rect::new(0.0, 0.0, 300.0, 400.0);
    let page = win.page(&data, &inv, &book).unwrap();
    assert!(page.no_source);
    let r = layout(area, &page).recovery;
    let hit = win
        .hit(area, &page, (r.x + r.w / 2.0, r.y + r.h / 2.0))
        .unwrap();
    assert!(matches!(hit, Hit::Recovery));
    win.act(&hit, false, &page);
    let page = win.page(&data, &inv, &book).unwrap();
    assert_eq!(page.categories, ["separator_t3", "washer_t1"]);
    assert_eq!(
        page.cards[0].recipe.as_deref(),
        Some("shardm_ore_separate_iron")
    );
    assert!(page.recovery.unwrap().recirculates);

    win.act(&Hit::Tab(1), false, &page);
    assert_eq!(win.page(&data, &inv, &book).unwrap().category, 1);
    win.go_back();
    assert_eq!(win.target(), Some(&origin));
    assert!(win.go_forward());
    assert_eq!(win.page(&data, &inv, &book).unwrap().category, 1);
}

#[test]
fn hidden_steps_cannot_create_a_visible_recovery_link() {
    let items = ItemRegistry::from_json(ITEMS).unwrap();
    let recipes = RecipeRegistry::from_json(&items, RECIPES).unwrap();
    let book = StationBook::default();
    let inv = Inventory::new(9);
    let item = items.id("tailings").unwrap();
    let mut win = RecipeWindow::default();
    win.open(Target::Item { item, uses: true });

    let mut later_only = RecipeRegistry::default();
    later_only
        .add(recipes.get("shardm_ore_wash_iron").unwrap().clone())
        .unwrap();
    let data = Data {
        items: &items,
        recipes: &later_only,
    };
    assert!(win.page(&data, &inv, &book).unwrap().recovery.is_none());

    let mut first_only = RecipeRegistry::default();
    first_only
        .add(recipes.get("shardm_ore_separate_iron").unwrap().clone())
        .unwrap();
    let data = Data {
        items: &items,
        recipes: &first_only,
    };
    let page = win.page(&data, &inv, &book).unwrap();
    win.act(&Hit::Recovery, false, &page);
    let page = win.page(&data, &inv, &book).unwrap();
    let route = page.recovery.unwrap();
    assert!(route.active);
    assert!(!route.complete);
    assert!(!route.recirculates);
    assert_eq!(page.categories, ["separator_t3"]);
}
