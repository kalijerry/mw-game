//! 野外装备、建造和守卫塔的工作台装配。只使用已登记的材料。

use super::super::set_recipes::{rows_to_recipes, Row};
use serde_json::Value;

const ROWS: &[Row] = &[
    (
        "area_upgrade_blank",
        1,
        &["WIW", "ICI"],
        &[("W", "wire"), ("I", "iron_plate"), ("C", "circuit")],
    ),
    (
        "area_upgrade_rate",
        1,
        &[" G ", "CBC", " G "],
        &[("G", "gear"), ("C", "circuit"), ("B", "area_upgrade_blank")],
    ),
    (
        "area_upgrade_saving",
        1,
        &["WRW", " B ", "WRW"],
        &[("W", "wire"), ("R", "resin"), ("B", "area_upgrade_blank")],
    ),
    (
        "precision_kit",
        1,
        &["GCG", "RAR"],
        &[
            ("G", "gear"),
            ("C", "circuit"),
            ("R", "iron_rod"),
            ("A", "plate_aluminum"),
        ],
    ),
    (
        "turret_upgrade_range",
        1,
        &["GLG", " P "],
        &[("G", "glass"), ("L", "iron_rod"), ("P", "precision_kit")],
    ),
    (
        "turret_upgrade_efficiency",
        1,
        &["WPW", "RCR"],
        &[
            ("W", "wire"),
            ("P", "precision_kit"),
            ("R", "resin"),
            ("C", "circuit"),
        ],
    ),
    (
        "turret_power_expander",
        1,
        &["WBW", "PCP"],
        &[
            ("W", "wire"),
            ("B", "suit_battery_t2"),
            ("P", "iron_plate"),
            ("C", "circuit"),
        ],
    ),
    (
        "guard_turret_t3",
        1,
        &["RPE", "TBT"],
        &[
            ("R", "turret_upgrade_range"),
            ("P", "turret_power_expander"),
            ("E", "turret_upgrade_efficiency"),
            ("T", "plate_titanium"),
            ("B", "guard_turret_t2"),
        ],
    ),
    ("wool", 1, &["FFF", "F F"], &[("F", "fiber")]),
    (
        "chitin",
        1,
        &["SRS", "RSR"],
        &[("S", "stone"), ("R", "resin")],
    ),
    (
        "membrane",
        1,
        &["CRC", "FCF"],
        &[("C", "cloth"), ("R", "resin"), ("F", "fiber")],
    ),
    (
        "wand_wood",
        1,
        &[" FR", " SF", "S  "],
        &[("F", "fiber"), ("R", "rope"), ("S", "stick")],
    ),
    (
        "pack_hose",
        1,
        &["MRM", " P ", "M M"],
        &[("M", "membrane"), ("R", "resin"), ("P", "pipe")],
    ),
    (
        "field_bedroll",
        1,
        &["WRW", "CCC"],
        &[("W", "wool"), ("R", "rope"), ("C", "cloth")],
    ),
    (
        "holo_glasses",
        1,
        &["GCG", "WAW"],
        &[
            ("G", "glass"),
            ("C", "circuit"),
            ("W", "wire"),
            ("A", "antler"),
        ],
    ),
    (
        "suit_battery_t3",
        1,
        &["WKW", "ABA"],
        &[
            ("W", "wire"),
            ("K", "precision_kit"),
            ("A", "plate_titanium"),
            ("B", "suit_battery_t2"),
        ],
    ),
    (
        "suit_drill_t3",
        1,
        &[" P ", "GDK", " H "],
        &[
            ("P", "plate_titanium"),
            ("G", "gear"),
            ("D", "suit_drill_t2"),
            ("K", "precision_kit"),
            ("H", "chitin"),
        ],
    ),
    (
        "nano_vial",
        1,
        &["GFG", " R "],
        &[("G", "glass"), ("F", "fat"), ("R", "resin")],
    ),
    (
        "suit_medkit_t4",
        1,
        &["VKV", "CMC"],
        &[
            ("V", "nano_vial"),
            ("K", "precision_kit"),
            ("C", "circuit"),
            ("M", "membrane"),
        ],
    ),
];

pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
