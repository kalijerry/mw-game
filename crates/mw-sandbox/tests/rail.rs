//! 铁轨方块与功能矿车主题的底座登记校验。

use mw_sandbox::builtin;
use mw_sandbox::rail::{
    is_rail_block, register_rail_blocks, ACTIVATOR_BLOCK, ALL_RAIL_BLOCKS, BOOSTER_BLOCK,
    DETECTOR_BLOCK, RAIL_BLOCK,
};
use mw_world::{BlockRegistry, Registry};

#[test]
fn rail_blocks_register_in_stable_order() {
    let mut reg = Registry::new();
    let ids = register_rail_blocks(&mut reg).unwrap();
    assert_eq!(ids.len(), 4);
    assert_eq!(
        ALL_RAIL_BLOCKS,
        [RAIL_BLOCK, BOOSTER_BLOCK, DETECTOR_BLOCK, ACTIVATOR_BLOCK]
    );
    for (&id, expected) in ids.iter().zip(ALL_RAIL_BLOCKS) {
        let def = reg.def(id).unwrap();
        assert_eq!(def.name, expected);
        assert!(!def.solid && !def.opaque && def.needs_support);
        assert!(is_rail_block(expected));
    }
    assert!(!is_rail_block("base:stone"));
}

#[test]
fn transport_theme_items_and_recipes_exist_standalone() {
    let (items, recipes) = builtin().unwrap();
    for key in [
        "rail",
        "rail_booster",
        "rail_detector",
        "rail_activator",
        "cart",
        "cart_chest",
        "cart_hopper",
        "cart_furnace",
        "cart_tnt",
    ] {
        assert!(items.id(key).is_some(), "missing item {key}");
        assert!(
            recipes.all().iter().any(|r| r.id == key),
            "missing recipe {key}"
        );
    }
}
