//! 看地方发电：潮汐机、喷气孔地热和余热回收从放置到出力。
use mw_content::default_items;

#[test]
fn the_new_generators_are_registered_and_craftable() {
    let (items, recipes) = default_items().unwrap();
    for key in ["tidal_turbine_t2", "heat_recovery_t2"] {
        let id = items.id(key).unwrap_or_else(|| panic!("缺 {key}"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
