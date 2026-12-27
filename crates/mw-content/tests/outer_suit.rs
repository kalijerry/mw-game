//! 外域防护服的每一件都有配方，配料一路都能在生存里拿到。

use mw_content::survival::{reachable_from, RAW};

const MADE: [&str; 21] = [
    "handheld_tap",
    "reef_bridge_plank",
    "mat_reef_crystal",
    "mat_reef_slag",
    "mat_seal_gasket",
    "mat_insulating_foam",
    "mat_shield_lead_alloy",
    "suit_core",
    "suit_insulation",
    "suit_seal",
    "suit_shield_t1",
    "suit_shield_t2",
    "suit_shield_t3",
    "suit_recharge_pack",
    "suit_gauge",
    "capsule_homing",
    "suit_helmet",
    "adapter_insulation",
    "adapter_sealed",
    "adapter_shield_t1",
    "adapter_shield_t2",
];

#[test]
fn suit_parts_are_craftable_from_what_the_worlds_give() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW
        .split_whitespace()
        .chain(["ore_reef_crystal", "ore_reef_slag"]);
    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    for key in MADE {
        let id = items.id(key).unwrap_or_else(|| panic!("{key} 未登记"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
        assert!(have.contains(key), "{key} 从原料走不到");
    }
}

#[test]
fn outer_plants_are_refined_and_the_harvest_is_used() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let plants = [
        ("specialty_near_spore_bloom", "harvest_near_spore"),
        ("specialty_near_rime_flower", "harvest_near_rime"),
        ("specialty_far_ash_cap", "harvest_far_ash"),
        ("specialty_far_slag_bloom", "harvest_far_slag"),
        ("specialty_deep_glow_lichen", "harvest_deep_glow"),
        ("specialty_reef_crystal", "harvest_reef_crystal"),
        ("specialty_reef_slag", "harvest_reef_slag"),
        ("specialty_reef_tundra", "harvest_reef_tundra"),
    ];
    let raw = RAW.split_whitespace().chain(plants.map(|p| p.0));
    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    for (_, harvest) in plants {
        assert!(have.contains(harvest), "{harvest} 从特产走不到");
        let id = items.id(harvest).unwrap();
        assert!(!recipes.uses(id).is_empty(), "{harvest} 没有去处");
    }
}
