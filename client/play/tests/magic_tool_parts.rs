//! 魔法刻印、区域器具和祭坛件在工作台做得出来。

#[test]
fn magic_tools_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "rune_blank",
        "sigil_haste",
        "sigil_compress",
        "sigil_light",
        "sigil_grow",
        "sigil_water",
        "sigil_swim",
        "area_grower",
        "area_placer",
        "area_leveler",
        "life_altar_portable",
        "life_altar_rune_orb",
        "life_altar_rune_capacity",
        "life_altar_rune_speed",
        "life_altar_core_t2",
        "life_altar_core_t3",
        "charm_nourish",
        "charm_reach",
        "bag_pouch",
        "parcel_packer",
        "parcel_unpacker",
        "crafting_crate",
        "essence_tank_linked",
        "essence_mirror",
        "node_tuner_cap",
        "node_tuner_regen",
        "augment_pod",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
