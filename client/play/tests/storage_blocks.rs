//! 就地存储的箱、罐、抽屉柜都能在工作台做出来。

#[test]
fn storage_blocks_can_be_crafted() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let mut keys: Vec<String> = [
        "chest_blast",
        "chest_display",
        "chest_vacuum",
        "tank_t1",
        "tank_t2",
        "tank_blast",
        "drawer_1",
        "drawer_2",
        "drawer_4",
        "drawer_slim_2",
        "drawer_slim_4",
        "drawer_hub",
        "drawer_depth_kit",
    ]
    .map(String::from)
    .into();
    keys.extend((1..=3).map(|t| format!("chest_t{t}")));
    keys.extend((0..=3).map(|t| format!("buffer_chest_t{t}")));
    keys.extend((0..=7).map(|t| format!("mass_tank_t{t}")));
    for key in keys {
        let id = items.id(&key).unwrap_or_else(|| panic!("没有物品 {key}"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
