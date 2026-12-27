//! 摆件、照明和实用方块的工作台配方（数量暂定）。
//!
//! 架子和画框早期就能做；灯具随电气时代，用铜线、玻璃和铁板或铝板。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "tool_rack",
        1,
        &["PSP", "S S"],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "display_rack",
        1,
        &["S S", "PPP", "S S"],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "picture_frame",
        2,
        &["SSS", "SPS", "SSS"],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "display_frame",
        2,
        &["SSS", "SGS", "SSS"],
        &[("S", "stick"), ("G", "glass")],
    ),
    (
        "map_frame",
        2,
        &["SSS", "SIS", "SSS"],
        &[("S", "stick"), ("I", "iron_ingot")],
    ),
    (
        "desk_bell",
        1,
        &[" B ", "BBB", " P "],
        &[("B", "plate_bronze"), ("P", "plank")],
    ),
    (
        "ceiling_lamp",
        2,
        &["III", "GWG"],
        &[("I", "iron_plate"), ("G", "glass"), ("W", "wire")],
    ),
    (
        "strip_light",
        4,
        &["GGG", "WWW", "III"],
        &[("I", "iron_plate"), ("G", "glass"), ("W", "wire")],
    ),
    (
        "lamp_post",
        1,
        &["GWG", " R ", " R "],
        &[("G", "glass"), ("W", "wire"), ("R", "iron_rod")],
    ),
    (
        "floodlight",
        1,
        &["ALA", "AWA", " R "],
        &[
            ("A", "plate_aluminum"),
            ("L", "lens"),
            ("W", "wire"),
            ("R", "iron_rod"),
        ],
    ),
    (
        "grow_lamp",
        2,
        &["AAA", "GWG", " C "],
        &[
            ("A", "plate_aluminum"),
            ("G", "glass"),
            ("W", "wire"),
            ("C", "circuit"),
        ],
    ),
    (
        "uv_lamp",
        2,
        &["AAA", "GCG", " W "],
        &[
            ("A", "plate_aluminum"),
            ("G", "glass"),
            ("C", "circuit"),
            ("W", "wire"),
        ],
    ),
    (
        "wireless_lever",
        2,
        &[" S ", "CWC"],
        &[("S", "stick"), ("C", "circuit"), ("W", "wire")],
    ),
    (
        "fluid_gauge",
        1,
        &["IGI", "IQI"],
        &[("I", "iron_plate"), ("G", "glass"), ("Q", "fluid_pipe")],
    ),
    (
        "lift_pad",
        2,
        &["III", "GCG"],
        &[("I", "iron_plate"), ("G", "gear"), ("C", "circuit")],
    ),
    (
        "bounce_pad",
        2,
        &["RRR", "I I"],
        &[("R", "plate_rubber"), ("I", "iron_ingot")],
    ),
    (
        "glider",
        1,
        &["CCC", "SCS", "S S"],
        &[("C", "cloth"), ("S", "stick")],
    ),
    ("scaffold", 8, &["SSS", " S ", "S S"], &[("S", "stick")]),
    (
        "rope_ladder",
        4,
        &["C C", "CSC", "C C"],
        &[("C", "cloth"), ("S", "stick")],
    ),
    (
        "rope_bridge",
        4,
        &["C C", "PPP"],
        &[("C", "cloth"), ("P", "plank")],
    ),
    (
        "boardwalk_plank",
        4,
        &["PPP", " I "],
        &[("P", "plank"), ("I", "iron_ingot")],
    ),
    (
        "marble",
        8,
        &["CGC", "GCG", "CGC"],
        &[("C", "cobble"), ("G", "glass")],
    ),
    (
        "metal_block",
        4,
        &["III", "I I", "III"],
        &[("I", "iron_plate")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn fixture_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
