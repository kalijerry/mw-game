//! 魔法装备：每件都有来历，而且穿得上、挖得动。

#[test]
fn magic_armor_and_tools_are_obtainable_and_usable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let made = |key: &str| {
        recipes
            .all()
            .iter()
            .any(|r| items.get(r.output.item).key == key)
    };
    let def = |key: &str| items.get(items.id(key).unwrap_or_else(|| panic!("{key} 没登记")));
    for part in ["helmet", "chest", "legs", "boots"] {
        let mut last = 0;
        for tier in 1..=5 {
            let key = format!("harmony_{part}_t{tier}");
            let armor = def(&key).armor.unwrap_or_else(|| panic!("{key} 穿不上"));
            assert!(made(&key), "{key} 做不出");
            assert!(armor.max_durability > last, "{key} 没有比上一级耐用");
            last = armor.max_durability;
        }
    }
    for kind in ["pickaxe", "axe", "shovel"] {
        let mut speed = 0;
        for key in [
            format!("infused_{kind}_t2"),
            format!("infused_{kind}_t3"),
            format!("decay_steel_{kind}_t4"),
            format!("decay_steel_{kind}_t5"),
        ] {
            let tool = def(&key).tool.unwrap_or_else(|| panic!("{key} 不是工具"));
            assert!(made(&key), "{key} 做不出");
            assert!(tool.speed_pct > speed, "{key} 没有更快");
            speed = tool.speed_pct;
        }
    }
    let book = mw_play::source_book(&items, &recipes);
    for key in [
        "infused_steel_ingot",
        "decay_steel_ingot",
        "work_jacket_t1",
        "work_jacket_t3",
        "work_hood_t3",
        "infused_hoe_t2",
        "infused_hoe_t3",
    ] {
        assert!(made(key) || !book.of(key).is_empty(), "{key} 没有来历");
    }
}

#[test]
fn the_magnet_charm_is_infused_and_pulls_when_worn() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    assert!(!book.of("charm_magnet").is_empty());
    let charm = mw_gear::tools_accessory_slots::trinket("base:charm_magnet").unwrap();
    assert_eq!(charm.value, 3);
}

#[test]
fn gloves_modules_and_focuses_are_obtainable_and_do_something() {
    use mw_gear::magic_fiber_weaving_equipment::{can_install, WORK_MODULES};
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    let made = |key: &str| {
        let recipe = recipes
            .all()
            .iter()
            .any(|r| items.get(r.output.item).key == key);
        recipe || !book.of(key).is_empty()
    };
    for tier in 1..=3 {
        let key = format!("work_gloves_t{tier}");
        assert!(made(&key), "{key} 做不出");
        let worn = mw_gear::tools_accessory_slots::trinket(&format!("base:{key}")).unwrap();
        assert_eq!(worn.value, 10 * tier);
    }
    for key in [
        "module_pace",
        "module_speed",
        "module_range",
        "module_spring",
        "module_tread",
    ] {
        assert!(made(key), "{key} 做不出");
        assert!(WORK_MODULES.iter().any(|m| m.0 == key));
        assert!(can_install(&[], key), "{key} 装不上");
    }
    for key in ["module_blank", "wand_focus_swap", "wand_focus_fill"] {
        assert!(made(key), "{key} 做不出");
    }
}
