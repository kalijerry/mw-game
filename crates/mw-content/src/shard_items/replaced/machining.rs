//! 切屑回炉，以及滚动轴承用在哪。机床工序在 `data/machining_chem.json`。
//! 缺中间物品的精简内容不接。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "remelt_steel_chips",
        "furnace_t2",
        ("iron_ingot", 1),
        &[("steel_chips", 6)],
    ),
    (
        "remelt_copper_chips",
        "furnace_t2",
        ("copper_ingot", 1),
        &[("copper_chips", 6)],
    ),
    // 混了磨料的屑只能降级回炉，损耗大一倍。
    (
        "remelt_mixed_chips",
        "furnace_t2",
        ("iron_ingot", 1),
        &[("mixed_chips", 12)],
    ),
    // 电机轴承的省料做法：现成的滚动轴承配一根轴套。
    (
        "motor_bearing_precision",
        "assembler",
        ("motor_bearing", 4),
        &[("ball_bearing", 2), ("rod_steel", 1)],
    ),
];

pub(super) fn add_machining(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready = ROWS
        .iter()
        .all(|(_, _, (out, _), inputs)| exists(out) && inputs.iter().all(|(item, _)| exists(item)));
    if !ready {
        return Ok(());
    }
    append_rows(catalog, ROWS)
}
