//! 物流件的主件和封闭、宽口管的工作台配方（数量暂定）。
//!
//! 主件是各类箱、管、面件配方里的中间料；模块、扩位件和提速件装到节点上才起作用；封闭管在标准管外加密封圈，宽口管用三份管料。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "part_seal_ring",
        4,
        &[" R ", "R R", " R "],
        &[("R", "resin")],
    ),
    ("part_spring", 2, &["R", "R", "R"], &[("R", "iron_rod")]),
    (
        "part_extract_head",
        1,
        &["G", "R"],
        &[("G", "gear"), ("R", "iron_rod")],
    ),
    (
        "part_valve",
        2,
        &["B", "R"],
        &[("B", "plate_brass"), ("R", "iron_rod")],
    ),
    (
        "part_drawer_slide",
        2,
        &["RIR"],
        &[("R", "iron_rod"), ("I", "iron_ingot")],
    ),
    (
        "part_convert_core",
        1,
        &[" G ", "PGP"],
        &[("G", "gear"), ("P", "iron_plate")],
    ),
    ("part_mesh", 2, &["WW", "WW"], &[("W", "wire")]),
    (
        "part_vacuum_fan",
        1,
        &[" P ", "PGP", " P "],
        &[("P", "iron_plate"), ("G", "gear")],
    ),
    (
        "part_blast_plate",
        4,
        &["SI", "IS"],
        &[("S", "plate_steel"), ("I", "iron_plate")],
    ),
    (
        "part_route_chip",
        1,
        &["W", "C"],
        &[("W", "wire"), ("C", "circuit")],
    ),
    (
        "part_cover_core_t0",
        2,
        &["IGI"],
        &[("I", "iron_ingot"), ("G", "gear")],
    ),
    (
        "part_pump_core_t0",
        1,
        &["QGQ"],
        &[("Q", "fluid_pipe"), ("G", "gear")],
    ),
    (
        "transfer_boost_kit",
        1,
        &["W", "G", "W"],
        &[("W", "wire"), ("G", "gear")],
    ),
    (
        "route_slot_kit",
        1,
        &["RCR"],
        &[("R", "iron_rod"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_receive",
        1,
        &["I", "C"],
        &[("I", "iron_plate"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_supply",
        1,
        &["C", "I"],
        &[("I", "iron_plate"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_maintain",
        1,
        &["ICI"],
        &[("I", "iron_plate"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_desk",
        1,
        &["G", "C"],
        &[("G", "glass"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_extract_t0",
        1,
        &["HC"],
        &[("H", "part_extract_head"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_extract_t1",
        1,
        &[" H ", "PMP"],
        &[
            ("H", "part_extract_head"),
            ("M", "route_mod_extract_t0"),
            ("P", "plate_aluminum"),
        ],
    ),
    (
        "route_mod_extract_t2",
        1,
        &[" H ", "PMP"],
        &[
            ("H", "part_extract_head"),
            ("M", "route_mod_extract_t1"),
            ("P", "plate_titanium"),
        ],
    ),
    (
        "route_mod_sweep",
        1,
        &["FC"],
        &[("F", "part_vacuum_fan"), ("C", "part_route_chip")],
    ),
    (
        "route_mod_terminus",
        1,
        &["CB"],
        &[("C", "part_route_chip"), ("B", "chest")],
    ),
    (
        "part_big_cell_core",
        1,
        &["SGS"],
        &[("S", "plate_steel"), ("G", "gear")],
    ),
    (
        "pipe_sealed_t0",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t0", 1, &["QQQ"], &[("Q", "pipe")]),
    (
        "pipe_wide_sealed_t0",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t0"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t1",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t1"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t1", 1, &["QQQ"], &[("Q", "pipe_t1")]),
    (
        "pipe_wide_sealed_t1",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t1"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t2",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t2"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t2", 1, &["QQQ"], &[("Q", "pipe_t2")]),
    (
        "pipe_wide_sealed_t2",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t2"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t3",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t3"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t3", 1, &["QQQ"], &[("Q", "pipe_t3")]),
    (
        "pipe_wide_sealed_t3",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t3"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t4",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t4"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t4", 1, &["QQQ"], &[("Q", "pipe_t4")]),
    (
        "pipe_wide_sealed_t4",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t4"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t5",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t5"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t5", 1, &["QQQ"], &[("Q", "pipe_t5")]),
    (
        "pipe_wide_sealed_t5",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t5"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t6",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t6"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t6", 1, &["QQQ"], &[("Q", "pipe_t6")]),
    (
        "pipe_wide_sealed_t6",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t6"), ("S", "part_seal_ring")],
    ),
    (
        "pipe_sealed_t7",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_t7"), ("S", "part_seal_ring")],
    ),
    ("pipe_wide_t7", 1, &["QQQ"], &[("Q", "pipe_t7")]),
    (
        "pipe_wide_sealed_t7",
        4,
        &[" Q ", "QSQ", " Q "],
        &[("Q", "pipe_wide_t7"), ("S", "part_seal_ring")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn logistics_part_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
