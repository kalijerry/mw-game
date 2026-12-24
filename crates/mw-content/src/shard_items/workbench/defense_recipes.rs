//! 防御设施与领地件的工作台配方（数量暂定）。
//!
//! 尖桩和路障早期就能做；守卫塔和警报器要铁件与电路；钥匙和家标记早期给。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "spike_stake",
        4,
        &["S S", "S S", "PPP"],
        &[("S", "stick"), ("P", "plank")],
    ),
    (
        "barricade",
        2,
        &["S S", "PPP", "S S"],
        &[("S", "cobble"), ("P", "plank")],
    ),
    (
        "snare_trap",
        2,
        &["R R", " I ", "R R"],
        &[("R", "rope"), ("I", "iron_ingot")],
    ),
    (
        "turret_wall",
        4,
        &["CIC", "CCC"],
        &[("C", "cobble"), ("I", "iron_plate")],
    ),
    (
        "guard_turret_t1",
        1,
        &[" R ", "IGI", "SSS"],
        &[
            ("R", "iron_rod"),
            ("I", "iron_plate"),
            ("G", "gear"),
            ("S", "stone"),
        ],
    ),
    (
        "guard_turret_t2",
        1,
        &["ACA", "ATA"],
        &[
            ("A", "plate_aluminum"),
            ("C", "circuit"),
            ("T", "guard_turret_t1"),
        ],
    ),
    (
        "alarm_siren",
        1,
        &[" I ", "IWI", "ICI"],
        &[("I", "iron_plate"), ("W", "wire"), ("C", "circuit")],
    ),
    (
        "key",
        2,
        &["R", "I"],
        &[("R", "iron_rod"), ("I", "iron_ingot")],
    ),
    (
        "home_anchor",
        1,
        &[" P ", " P ", "CCC"],
        &[("P", "plank"), ("C", "cobble")],
    ),
    (
        "claim_boundary",
        4,
        &["P", "C", "C"],
        &[("P", "plank"), ("C", "cobble")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn defense_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
