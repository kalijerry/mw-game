//! 就地存储的工作台配方：高档箱、缓冲箱、特种箱、储罐、单液库和抽屉柜（数量暂定）。
//!
//! 档位按时代：铜箍箱和铜罐随铜，铁皮箱和抽屉柜随铁，钢柜和钢罐随钢，
//! 过滤与信号类随铝。单液库每级用上一级做底座，加本时代的板。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

/// 四面包板：中间放底座。
const WRAP: &[&str] = &[" P ", "PBP", " P "];
/// 上下加固：缓冲箱的摆法。
const BRACE: &[&str] = &["PPP", " B ", "PPP"];
/// 抽屉柜：木框里放箱子。
const DRAWER_1: &[&str] = &["PIP", "PBP", "PPP"];
const DRAWER_2: &[&str] = &["PPP", "IBI", "PPP"];
const DRAWER_4: &[&str] = &["PIP", "IBI", "PIP"];
const DRAWER: &[(&str, &str)] = &[("P", "plank"), ("I", "part_drawer_slide"), ("B", "chest")];

/// 底座加一种板。
macro_rules! on {
    ($base:literal, $plate:literal) => {
        &[("B", $base), ("P", $plate)]
    };
}

const ROWS: &[Row] = &[
    ("chest_t1", 1, &["B", "P"], on!("chest", "copper_ingot")),
    ("chest_t2", 1, WRAP, on!("chest_t1", "iron_ingot")),
    ("chest_t3", 1, WRAP, on!("chest_t2", "plate_steel")),
    ("buffer_chest_t0", 1, BRACE, on!("chest", "iron_ingot")),
    (
        "buffer_chest_t1",
        1,
        BRACE,
        on!("buffer_chest_t0", "plate_brass"),
    ),
    (
        "buffer_chest_t2",
        1,
        BRACE,
        on!("buffer_chest_t1", "plate_aluminum"),
    ),
    (
        "buffer_chest_t3",
        1,
        BRACE,
        on!("buffer_chest_t2", "plate_titanium"),
    ),
    (
        "chest_blast",
        1,
        &["PPP", "PBP", "PPP"],
        on!("chest_t2", "part_blast_plate"),
    ),
    (
        "chest_display",
        1,
        &["GGG", "GBG", "GGG"],
        &[("G", "glass"), ("B", "chest_t1")],
    ),
    (
        "chest_vacuum",
        1,
        &["PCP", " B ", " F "],
        &[
            ("P", "plate_aluminum"),
            ("C", "circuit"),
            ("B", "chest_t2"),
            ("F", "part_vacuum_fan"),
        ],
    ),
    ("tank_t1", 1, WRAP, on!("tank", "copper_plate")),
    ("tank_t2", 1, WRAP, on!("tank_t1", "plate_steel")),
    (
        "tank_blast",
        1,
        &["PPP", "PBP", "PPP"],
        on!("tank_t1", "part_blast_plate"),
    ),
    (
        "mass_tank_t0",
        1,
        &["PPP", "KB ", "PPP"],
        &[
            ("B", "tank_t2"),
            ("P", "plate_steel"),
            ("K", "part_big_cell_core"),
        ],
    ),
    ("mass_tank_t1", 1, WRAP, on!("mass_tank_t0", "plate_brass")),
    (
        "mass_tank_t2",
        1,
        WRAP,
        on!("mass_tank_t1", "plate_aluminum"),
    ),
    (
        "mass_tank_t3",
        1,
        BRACE,
        on!("mass_tank_t2", "plate_aluminum"),
    ),
    (
        "mass_tank_t4",
        1,
        WRAP,
        on!("mass_tank_t3", "plate_titanium"),
    ),
    (
        "mass_tank_t5",
        1,
        WRAP,
        on!("mass_tank_t4", "plate_tungsten"),
    ),
    (
        "mass_tank_t6",
        1,
        WRAP,
        on!("mass_tank_t5", "plate_platinum"),
    ),
    (
        "mass_tank_t7",
        1,
        BRACE,
        on!("mass_tank_t6", "plate_platinum"),
    ),
    ("drawer_1", 1, DRAWER_1, DRAWER),
    ("drawer_2", 1, DRAWER_2, DRAWER),
    ("drawer_4", 1, DRAWER_4, DRAWER),
    ("drawer_slim_2", 2, &["IBI", "PPP"], DRAWER),
    ("drawer_slim_4", 2, &["IBI", "PIP"], DRAWER),
    (
        "drawer_hub",
        1,
        &["PIP", "ICI", "PIP"],
        &[("P", "plate_brass"), ("I", "iron_ingot"), ("C", "chest")],
    ),
    (
        "drawer_hub_relay",
        1,
        &["PIP", " R ", "PIP"],
        &[("P", "plank"), ("I", "iron_plate"), ("R", "iron_rod")],
    ),
    (
        "drawer_depth_kit",
        1,
        &["P P", "PIP"],
        &[("P", "plank"), ("I", "iron_plate")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn storage_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
