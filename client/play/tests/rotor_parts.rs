//! 叶轮和木柴在工作台做得出来。

#[test]
fn rotors_and_firewood_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "turbine_rotor_iron",
        "turbine_rotor_steel",
        "turbine_rotor_titanium",
        "turbine_rotor_refractory",
        "firewood",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
