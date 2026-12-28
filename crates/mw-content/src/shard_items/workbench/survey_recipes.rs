//! 勘测件、量尺、镜片和门地址簿的工作台配方（数量暂定）。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "measure_tape",
        1,
        &["CC", " I"],
        &[("C", "cloth"), ("I", "iron_ingot")],
    ),
    ("lens", 2, &[" G ", "GGG", " G "], &[("G", "glass")]),
    (
        "gate_address_book",
        1,
        &["PC", "PP"],
        &[("P", "cloth"), ("C", "circuit")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn survey_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
