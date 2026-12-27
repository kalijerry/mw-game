//! 合成手具：合成时扣耐久、不消耗；配方填料认得磨损过的手具。

use mw_items::fill_plan::{plan_fill, FillMode, FillSnapshot};
use mw_items::{Grid, Inventory, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

fn tables() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"hammer","name":"锤","category":"tool","max_stack":1,"durability":3,"grid_tool":true},
            {"key":"ore","name":"矿","category":"material"},
            {"key":"dust","name":"粉","category":"material"}]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[{"id":"dust","station":"hand","shapeless":["hammer","ore"],
            "output":{"item":"dust","count":2}}]}"#,
    )
    .unwrap();
    (items, recipes)
}

fn stack(items: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(items.id(key).unwrap(), count)
}

#[test]
fn each_craft_wears_the_tool_until_it_breaks() {
    let (items, recipes) = tables();
    let mut grid = Grid::new(2, 2);
    grid.cells.set(0, Some(stack(&items, "hammer", 1)));
    grid.cells.set(1, Some(stack(&items, "ore", 5)));
    for left in [2, 1] {
        assert_eq!(
            grid.craft_once(&items, &recipes),
            Some(stack(&items, "dust", 2))
        );
        let hammer = grid.cells.get(0).unwrap();
        assert_eq!(items.tool_durability(hammer), Some((left, 3)));
    }
    assert!(grid.craft_once(&items, &recipes).is_some());
    assert_eq!(grid.cells.get(0), None, "耐久用尽，锤子没了");
    assert_eq!(grid.cells.get(1).map(|s| s.count), Some(2));
    assert_eq!(grid.craft_once(&items, &recipes), None);
}

#[test]
fn batch_crafting_conserves_every_count() {
    let (items, recipes) = tables();
    let mut grid = Grid::new(2, 2);
    grid.cells.set(0, Some(stack(&items, "hammer", 1)));
    grid.cells.set(1, Some(stack(&items, "ore", 64)));
    let mut inv = Inventory::new(9);
    assert_eq!(grid.craft_all_into(&items, &recipes, &mut inv), 3);
    assert_eq!(inv.count(items.id("dust").unwrap()), 6);
    assert_eq!(grid.cells.get(1).map(|s| s.count), Some(61));
}

#[test]
fn filling_a_recipe_keeps_the_wear_and_is_not_limited_to_one_batch() {
    let (items, recipes) = tables();
    let worn = items.damage_tool(stack(&items, "hammer", 1), 1).unwrap();
    let mut player = PlayerInv::new();
    player.inv.set(0, Some(worn));
    player.inv.set(1, Some(stack(&items, "ore", 40)));
    let recipe = recipes.get("dust").unwrap();
    let snap = FillSnapshot::from_player(&player, &[]);
    let plan = plan_fill(&items, &snap, recipe, 2, FillMode::MaxBatch).unwrap();
    assert_eq!(plan.batches, 40);
    assert_eq!(plan.target_grid[0], Some(worn), "磨损不能被填料抹掉");
    assert_eq!(plan.target_grid[1], Some(stack(&items, "ore", 40)));

    // 已经摆在格子里的磨损手具原地留用。
    player.inv.set(0, None);
    player.grid.set(0, Some(worn));
    let snap = FillSnapshot::from_player(&player, &[]);
    let plan = plan_fill(&items, &snap, recipe, 2, FillMode::Once).unwrap();
    assert_eq!(plan.target_grid[0], Some(worn));
    assert!(plan.returns.is_empty());
}

#[test]
fn a_grid_tool_needs_durability() {
    let text =
        r#"{"items":[{"key":"h","name":"锤","category":"tool","max_stack":1,"grid_tool":true}]}"#;
    assert!(ItemRegistry::from_json(text).is_err());
}
