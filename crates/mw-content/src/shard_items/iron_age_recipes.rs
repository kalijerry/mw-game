//! 炉温由送风方式决定。块炼炉用内置风箱，鼓风炉需要外部动力。
use super::era_recipes::{row, Row};
use serde_json::{json, Value};

pub(super) fn bellows(exists: &impl Fn(&str) -> bool) -> Option<Value> {
    ["plank", "stick", "cloth", "clay", "hand_bellows"]
        .iter()
        .all(|k| exists(k))
        .then(|| {
            json!({
            "id":"shardm_era_hand_bellows","station":"workbench",
            "shape":["PPP","CCN","PPS"],"key":{"P":"plank","S":"stick","C":"cloth","N":"clay"},
            "output":{"item":"hand_bellows","count":1}
            })
        })
}

pub(super) const IRON: &[Row] = &[
    row(
        "iron_iron_bloom_charcoal",
        "bloomery",
        &[("iron_ore", 4), ("charcoal", 2)],
        ("iron_bloom", 4),
        None,
        16_000,
    ),
    row(
        "iron_wrought_iron_iron_bloom",
        "anvil",
        &[("iron_bloom", 4)],
        ("wrought_iron", 4),
        Some(("slag", 1)),
        8_000,
    ),
    row(
        "iron_brick_clay",
        "bloomery",
        &[("slag", 1), ("clay", 2)],
        ("brick", 3),
        None,
        6_000,
    ),
    row(
        "iron_case_iron_charcoal",
        "bloomery",
        &[("wrought_iron", 4), ("charcoal", 1)],
        ("case_iron", 4),
        None,
        12_000,
    ),
    row(
        "iron_iron_plate_seed_oil",
        "anvil",
        &[("case_iron", 4), ("seed_oil", 1)],
        ("iron_plate", 6),
        None,
        6_000,
    ),
    row(
        "iron_iron_plate_fat",
        "anvil",
        &[("case_iron", 4), ("fat", 1)],
        ("iron_plate", 6),
        None,
        6_000,
    ),
    row(
        "iron_iron_ingot_wrought_iron",
        "anvil",
        &[("wrought_iron", 4)],
        ("iron_ingot", 4),
        None,
        4_000,
    ),
    row(
        "iron_pig_iron_charcoal",
        "wheel_blast",
        &[("iron_ore", 6), ("charcoal", 2)],
        ("pig_iron", 6),
        None,
        12_000,
    ),
    row(
        "iron_gear_clay",
        "bloomery",
        &[("pig_iron", 3), ("clay", 1)],
        ("gear", 3),
        None,
        8_000,
    ),
    row(
        "iron_wrought_iron_pig_iron",
        "anvil",
        &[("pig_iron", 3)],
        ("wrought_iron", 2),
        Some(("slag", 1)),
        8_000,
    ),
    row(
        "iron_glass_melt_charcoal",
        "bloomery",
        &[("sand", 4), ("ash_plant", 1), ("charcoal", 1)],
        ("glass_melt", 4),
        None,
        8_000,
    ),
    row(
        "iron_glass_glass_melt",
        "anvil",
        &[("glass_melt", 4)],
        ("glass", 6),
        None,
        4_000,
    ),
    row(
        "iron_blown_flask_glass_melt",
        "wheel_blast",
        &[("glass_melt", 2)],
        ("blown_flask", 2),
        None,
        6_000,
    ),
    row(
        "iron_lantern_iron_rod",
        "anvil",
        &[("blown_flask", 2), ("seed_oil", 1), ("iron_rod", 1)],
        ("lantern", 2),
        None,
        4_000,
    ),
    row(
        "iron_ash_glaze_quartz",
        "bloomery",
        &[("ash_plant", 1), ("quartz", 1)],
        ("ash_glaze", 4),
        None,
        6_000,
    ),
    row(
        "iron_tile_ceramic_clay",
        "bloomery",
        &[("ash_glaze", 4), ("clay", 4)],
        ("tile_ceramic", 8),
        None,
        8_000,
    ),
    row(
        "iron_plank2_log",
        "shaft_workshop",
        &[("log", 4)],
        ("plank", 20),
        Some(("sawdust", 2)),
        6_000,
    ),
    row(
        "iron_tanned_leather_ash_plant",
        "shaft_workshop",
        &[("hide", 4), ("ash_plant", 2)],
        ("tanned_leather", 6),
        None,
        8_000,
    ),
    row(
        "iron_flour_rye_produce_rye",
        "shaft_workshop",
        &[("produce_rye", 8)],
        ("flour_rye", 8),
        Some(("bran", 2)),
        8_000,
    ),
    row(
        "iron_seed_oil_produce_maize",
        "shaft_workshop",
        &[("produce_maize", 4)],
        ("seed_oil", 2),
        None,
        6_000,
    ),
];

pub(super) fn station(key: &str) -> Option<([&'static str; 3], Value)> {
    Some(match key {
        "bloomery" => (
            ["BCB", "B F", "BBB"],
            json!({"B":"brick","C":"clay","F":"hand_bellows"}),
        ),
        "wheel_blast" => (
            ["BFB", "GLG", "BSB"],
            json!({"B":"brick","F":"hand_bellows","G":"gear","L":"linkage","S":"drive_shaft"}),
        ),
        "shaft_workshop" => (
            ["PGP", "SLI", "PPP"],
            json!({"P":"plank","G":"gear","S":"drive_shaft","L":"linkage","I":"iron_ingot"}),
        ),
        _ => return None,
    })
}
