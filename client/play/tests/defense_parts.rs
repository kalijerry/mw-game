//! 防御设施和领地件在工作台做得出来。

#[test]
fn defense_parts_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "spike_stake",
        "barricade",
        "snare_trap",
        "turret_wall",
        "guard_turret_t1",
        "guard_turret_t2",
        "alarm_siren",
        "key",
        "home_anchor",
        "claim_boundary",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
