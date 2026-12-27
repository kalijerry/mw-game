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
        "area_link",
        "area_builder_l3",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}

#[cfg(feature = "factory")]
#[test]
fn linked_pack_keeps_its_save_key_without_a_crafting_route() {
    use mw_play::Edition;
    for edition in [Edition::Full, Edition::Light] {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let linked = items.id("pack_linked").expect("旧存档仍要识别联线背包");
        assert_eq!(items.get(linked).key, "pack_linked");
        assert!(
            recipes.makers(linked).is_empty(),
            "联线存取接通前不能消耗三档箱子"
        );
        assert!(!recipes.makers(items.id("freq_pouch").unwrap()).is_empty());
    }
}
