//! 水力作坊的锻锤：铁砧上的每道锻打，水轮带着快一倍。
use super::era_recipes::{row, Row};

pub(super) const TRIP: &[Row] = &[
    row(
        "trip_wrought_iron_iron_bloom",
        "trip_hammer",
        &[("iron_bloom", 4)],
        ("wrought_iron", 4),
        Some(("slag", 1)),
        4_000,
    ),
    row(
        "trip_iron_plate_seed_oil",
        "trip_hammer",
        &[("case_iron", 4), ("seed_oil", 1)],
        ("iron_plate", 6),
        None,
        3_000,
    ),
    row(
        "trip_iron_plate_fat",
        "trip_hammer",
        &[("case_iron", 4), ("fat", 1)],
        ("iron_plate", 6),
        None,
        3_000,
    ),
    row(
        "trip_iron_ingot_wrought_iron",
        "trip_hammer",
        &[("wrought_iron", 4)],
        ("iron_ingot", 4),
        None,
        2_000,
    ),
    row(
        "trip_wrought_iron_pig_iron",
        "trip_hammer",
        &[("pig_iron", 3)],
        ("wrought_iron", 2),
        Some(("slag", 1)),
        4_000,
    ),
    row(
        "trip_glass_glass_melt",
        "trip_hammer",
        &[("glass_melt", 4)],
        ("glass", 6),
        None,
        2_000,
    ),
    row(
        "trip_lantern_iron_rod",
        "trip_hammer",
        &[("blown_flask", 2), ("seed_oil", 1), ("iron_rod", 1)],
        ("lantern", 2),
        None,
        2_000,
    ),
];
