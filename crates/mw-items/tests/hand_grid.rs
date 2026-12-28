//! 随身 2×2 与工作台的分界只看摆法大小：摆得下的工作台配方在背包里也能做。
use mw_items::craft_plan::WorkstationTier;
use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};

fn fixture() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{"items":[{"key":"clod","name":"土块","category":"material"},
        {"key":"soil","name":"泥土","category":"material"},
        {"key":"beam","name":"梁","category":"material"}]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[
        {"id":"soil","station":"workbench","shape":["cc","cc"],"key":{"c":"clod"},"output":{"item":"soil","count":4}},
        {"id":"beam","station":"workbench","shape":["ccc"],"key":{"c":"clod"},"output":{"item":"beam","count":1}}]}"#,
    )
    .unwrap();
    (items, recipes)
}

#[test]
fn a_two_by_two_workbench_recipe_crafts_in_the_hand_grid() {
    let (items, recipes) = fixture();
    let clod = ItemStack::new(items.id("clod").unwrap(), 1);
    let mut grid = Grid::new(2, 2);
    for i in 0..4 {
        grid.cells.set(i, Some(clod));
    }
    let out = grid.preview(&recipes).expect("背包里应能合出泥土");
    assert_eq!((out.item, out.count), (items.id("soil").unwrap(), 4));
    let soil = recipes.get("soil").unwrap();
    assert!(WorkstationTier::Hand2x2.allows(soil));
    assert!(mw_items::fill_plan::recipe_layout(soil, 2).is_some());
}

#[test]
fn a_three_wide_recipe_still_needs_the_workbench() {
    let (_, recipes) = fixture();
    let beam = recipes.get("beam").unwrap();
    assert!(!WorkstationTier::Hand2x2.allows(beam));
    assert!(WorkstationTier::Workbench3x3.allows(beam));
    assert!(mw_items::fill_plan::recipe_layout(beam, 2).is_none());
}
