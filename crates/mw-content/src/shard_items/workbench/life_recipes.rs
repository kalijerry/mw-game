//! 生命祭坛组件。四种区域装置共用底座，刻印或工具决定用途。
use super::super::set_recipes::{rows_to_recipes, Row};
use serde_json::Value;

const ROWS: &[Row] = &[
    (
        "organic_waste",
        4,
        &["WF", "FW"],
        &[("W", "produce_wheat"), ("F", "fiber")],
    ),
    (
        "life_altar_base",
        1,
        &["SRS", "BBB"],
        &[("S", "stone"), ("R", "rune_blank"), ("B", "plate_bronze")],
    ),
    (
        "life_orb_t1",
        1,
        &[" G ", "GOG", " Q "],
        &[
            ("G", "glass"),
            ("O", "life_altar_rune_orb"),
            ("Q", "quartz"),
        ],
    ),
    (
        "life_orb_t2",
        1,
        &[" S ", "COC", " S "],
        &[
            ("S", "plate_steel"),
            ("O", "life_orb_t1"),
            ("C", "life_altar_rune_capacity"),
        ],
    ),
    (
        "life_orb_t3",
        1,
        &[" T ", "FOF", " T "],
        &[
            ("T", "plate_titanium"),
            ("O", "life_orb_t2"),
            ("F", "life_altar_rune_flow"),
        ],
    ),
    (
        "life_altar_rune_efficiency",
        1,
        &[" Q ", "ACA", " Q "],
        &[
            ("Q", "quartz"),
            ("C", "life_altar_rune_capacity"),
            ("A", "plate_titanium"),
        ],
    ),
    (
        "life_altar_rune_flow",
        1,
        &[" Q ", "ASA", " Q "],
        &[
            ("Q", "quartz"),
            ("S", "life_altar_rune_speed"),
            ("A", "plate_titanium"),
        ],
    ),
    (
        "area_harvester",
        1,
        &[" X ", "GBG"],
        &[("X", "sigil_grow"), ("B", "life_altar_base"), ("G", "gear")],
    ),
    (
        "area_collector",
        1,
        &[" X ", "GBG"],
        &[("X", "chest"), ("B", "life_altar_base"), ("G", "gear")],
    ),
    (
        "area_lighter",
        1,
        &[" X ", "GBG"],
        &[
            ("X", "sigil_light"),
            ("B", "life_altar_base"),
            ("G", "gear"),
        ],
    ),
    (
        "area_irrigator",
        1,
        &[" X ", "GBG"],
        &[
            ("X", "sigil_water"),
            ("B", "life_altar_base"),
            ("G", "gear"),
        ],
    ),
];
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
