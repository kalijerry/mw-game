//! 用一座遗迹的八箱材料走通岩锯、修复与工艺图，全部用真实工作台匹配。
use mw_items::{Grid, ItemStack};
use std::collections::BTreeMap;

#[test]
fn one_site_pays_for_the_saws_and_the_alternative_recipes() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let id = |key: &str| items.id(key).unwrap_or_else(|| panic!("缺少 {key}"));
    let mut stock = BTreeMap::new();
    for k in [
        "stick",
        "iron_ingot",
        "copper_ingot",
        "sand",
        "cobble",
        "clay",
        "glass",
        "charcoal",
        "chest",
        "stone",
    ] {
        stock.insert(id(k), 32u32);
    }
    for k in [
        "ruin_trace",
        "ruin_scrap_gear",
        "ruin_scrap_motor",
        "ruin_scrap_board",
        "ruin_scrap_coil",
        "ruin_scrap_valve",
        "ruin_scrap_casing",
    ] {
        stock.insert(id(k), 2);
    }
    for k in [
        "tool_probe_rod",
        "stone_powder",
        "drill_fluid",
        "mat_backfill_binder",
        "backfill",
        "ruin_map_item",
        "tool_rock_saw_t1",
        "ruin_drive",
        "ruin_drive",
        "tool_rock_saw_t2",
        "ruin_relay",
        "ruin_relay",
        "tool_rock_saw_t3",
        "ruin_pump",
        "ruin_pump",
        "ruin_pattern",
        "gear",
        "signal_lamp",
        "hopper",
        "bucket",
        "ruin_marker",
        "ruin_door_t1",
        "ruin_door_t2",
    ] {
        let r = recipes.get(&format!("ruins_{k}")).unwrap();
        let mut grid = Grid::new(3, 3);
        let mut slot = 0;
        for input in r.ingredients() {
            let available = stock.entry(input.item).or_default();
            *available = available
                .checked_sub(input.count)
                .unwrap_or_else(|| panic!("{k} 缺 {}", items.get(input.item).key));
            for _ in 0..input.count {
                grid.cells.set(slot, Some(ItemStack::new(input.item, 1)));
                slot += 1;
            }
        }
        let output = grid.preview(&recipes).unwrap();
        assert_eq!(output.item, id(k));
        *stock.entry(output.item).or_default() += output.count;
    }
    for (k, n) in [("gear", 4), ("signal_lamp", 3), ("hopper", 2)] {
        assert_eq!(stock[&id(k)], n);
        assert!(recipes
            .makers(id(k))
            .iter()
            .any(|r| !r.id.starts_with("ruins_")));
    }
    assert_eq!(stock[&id("ruin_pattern")], 1);
    assert_eq!(stock[&id("tool_rock_saw_t3")], 1);
}

#[test]
fn seals_and_spare_part_routes_are_craftable() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for k in [
        "ruin_marker",
        "ruin_door_t1",
        "ruin_door_t2",
        "ruin_door_t3",
        "rail",
        "signal_wire",
        "stone",
    ] {
        let recipe = recipes.get(&format!("ruins_{k}")).unwrap();
        assert_eq!(recipe.output.item, items.id(k).unwrap());
        assert_eq!(recipe.station, "workbench");
    }
}
