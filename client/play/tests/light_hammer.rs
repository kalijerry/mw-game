//! 轻量版的手工矿锤：两把锤子摆得出来，砸一块矿出两份粉，且和已有配方不撞摆法。

use mw_items::{Grid, ItemStack, RecipeRegistry};

const DATA: &str = include_str!("../../../crates/mw-packs/data/editions/light/recipes/hammer.json");

#[test]
fn hammers_double_ore_on_top_of_the_full_tables() {
    let (items, full) = mw_play::default_items().unwrap();
    let table = DATA.replacen("\"add\"", "\"recipes\"", 1);
    let mut recipes = RecipeRegistry::default();
    for r in full.all() {
        recipes.add(r.clone()).unwrap();
    }
    for r in mw_items::recipe_data::parse(&items, &table).unwrap() {
        recipes.add(r).unwrap();
    }
    let stack = |key: &str| Some(ItemStack::new(items.id(key).unwrap(), 1));

    for metal in ["copper", "iron"] {
        let (hammer, ingot) = (format!("{metal}_hammer"), format!("{metal}_ingot"));
        let mut bench = Grid::new(3, 3);
        for slot in [0, 1, 2] {
            bench.cells.set(slot, stack(&ingot));
        }
        bench.cells.set(4, stack("stick"));
        assert_eq!(bench.preview(&recipes), stack(&hammer), "{hammer}");

        for ore in ["copper", "iron"] {
            let mut hand = Grid::new(2, 2);
            hand.cells.set(0, stack(&hammer));
            hand.cells.set(1, stack(&format!("{ore}_ore")));
            let out = hand.craft_once(&items, &recipes).unwrap();
            assert_eq!(items.get(out.item).key, format!("{ore}_dust"));
            assert_eq!(out.count, 2);
            assert!(hand.cells.get(0).is_some(), "锤子留在格子里");
            assert_eq!(hand.cells.get(1), None);
        }
    }
}
