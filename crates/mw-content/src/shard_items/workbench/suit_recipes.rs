//! 动力服升级件、远行与联线背囊、区域建造器的工作台配方（数量暂定）。
//!
//! 二级件随电气时代用铝和电路，三、四级件用钛；建造器三型拿二型做底座。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "suit_battery_t2",
        1,
        &["AWA", "ACA", "AWA"],
        &[("A", "plate_aluminum"), ("W", "wire"), ("C", "circuit")],
    ),
    (
        "suit_drill_t2",
        1,
        &["AG ", "ACG", " AR"],
        &[
            ("A", "plate_aluminum"),
            ("G", "gear"),
            ("C", "circuit"),
            ("R", "rod_titanium"),
        ],
    ),
    (
        "suit_thruster_t3",
        1,
        &["T T", "TCT", "R R"],
        &[("T", "plate_titanium"), ("C", "circuit"), ("R", "pipe")],
    ),
    (
        "suit_shield_chest_t4",
        1,
        &["T T", "TCT", "TWT"],
        &[("T", "plate_tungsten"), ("C", "circuit"), ("W", "wire")],
    ),
    (
        "pack_expedition",
        1,
        &["CRC", "CHC", "CCC"],
        &[("C", "cloth"), ("R", "rope"), ("H", "chest")],
    ),
    (
        "pack_linked",
        1,
        &["CWC", "CTC", "CCC"],
        &[("C", "cloth"), ("W", "wire"), ("T", "chest_t3")],
    ),
    (
        "area_link",
        1,
        &[" C ", "AWA"],
        &[("C", "circuit"), ("A", "plate_aluminum"), ("W", "wire")],
    ),
    (
        "area_builder_l3",
        1,
        &["TCT", "TBT", "TGT"],
        &[
            ("T", "plate_titanium"),
            ("C", "circuit"),
            ("B", "area_builder_l2"),
            ("G", "gear"),
        ],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn suit_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
