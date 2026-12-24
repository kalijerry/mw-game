//! 成套建筑件都有工作台配方，且没有两条工作台配方摆法与用料完全相同。

#[test]
fn set_blocks_can_be_crafted() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "catwalk_wood",
        "catwalk_glass",
        "catwalk_iron",
        "catwalk_steel",
        "catwalk_titanium",
        "catwalk_rail_iron",
        "catwalk_rail_steel",
        "catwalk_rail_titanium",
        "catwalk_stair_iron",
        "catwalk_stair_steel",
        "catwalk_stair_titanium",
        "catwalk_ladder_iron",
        "catwalk_ladder_titanium",
        "catwalk_cable",
        "door_wood",
        "door_saloon",
        "door_bars",
        "door_sliding",
        "door_airlock",
        "hatch_steel",
        "fence_gate_steel",
        "pressure_plate_steel",
        "stove_hub",
        "stove_electric_t1",
        "cookware_board",
        "cookware_pan",
        "cookware_earth_oven",
        "cookware_juicer",
        "cookware_ferment_jar",
    ] {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}

#[test]
fn no_two_grid_recipes_share_a_pattern() {
    let (_, recipes) = mw_play::default_items().unwrap();
    let grid: Vec<_> = recipes.all().iter().filter(|r| r.is_grid()).collect();
    let mut clash = Vec::new();
    for (i, a) in grid.iter().enumerate() {
        for b in &grid[i + 1..] {
            if a.kind == b.kind && a.output != b.output {
                clash.push(format!("{} = {}", a.id, b.id));
            }
        }
    }
    assert!(clash.is_empty(), "摆法相同的配方：{clash:?}");
}
