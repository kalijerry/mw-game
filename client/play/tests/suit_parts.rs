//! 动力服升级件、背囊和区域建造器在工作台做得出来。

#[test]
fn suit_parts_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "suit_battery_t2",
        "suit_drill_t2",
        "suit_thruster_t3",
        "suit_shield_chest_t4",
        "pack_expedition",
        "pack_linked",
        "area_link",
        "area_builder_l3",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
