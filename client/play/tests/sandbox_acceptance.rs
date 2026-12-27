//! 纯沙盒的合成链：原木到木板、木棒、工作台、木镐和储物箱。装配与同种子一致性见 `sandbox_determinism.rs`。
//! 本文件在 `--no-default-features` 与默认特性下均参与编译与执行。

use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};

fn craft_once(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    dim: usize,
    cells: &[(usize, &str)],
) -> ItemStack {
    let mut grid = Grid::new(dim, dim);
    for &(slot, key) in cells {
        let id = items.id(key).unwrap_or_else(|| panic!("缺少物品 {key}"));
        grid.cells.set(slot, Some(ItemStack::new(id, 1)));
    }
    assert!(grid.find(recipes).is_some(), "应匹配配方");
    grid.craft_once(items, recipes).expect("应合成出产物")
}

#[test]
fn sandbox_crafts_from_a_log_up_to_a_pick_and_a_chest() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let (items, recipes) = (&items, &recipes);

    // 2x2 随身合成：原木 -> 木板 -> 木棒 + 工作台。
    let planks = craft_once(items, recipes, 2, &[(0, "log")]);
    assert_eq!(
        (items.get(planks.item).key.as_str(), planks.count),
        ("plank", 4)
    );
    let sticks = craft_once(items, recipes, 2, &[(0, "plank"), (2, "plank")]);
    assert_eq!(
        (items.get(sticks.item).key.as_str(), sticks.count),
        ("stick", 4)
    );
    let bench = craft_once(
        items,
        recipes,
        2,
        &[(0, "plank"), (1, "plank"), (2, "plank"), (3, "plank")],
    );
    assert_eq!(items.get(bench.item).key, "workbench");

    // 3x3 工作台合成：木镐 + 普通储物箱。
    let pick = craft_once(
        items,
        recipes,
        3,
        &[
            (0, "plank"),
            (1, "plank"),
            (2, "plank"),
            (4, "stick"),
            (7, "stick"),
        ],
    );
    assert_eq!(items.get(pick.item).key, "wooden_pick");
    let benches = [0, 1, 2, 3, 5, 6, 7, 8].map(|s| (s, "plank"));
    let chest = craft_once(items, recipes, 3, &benches);
    assert_eq!(items.get(chest.item).key, "chest");
}
