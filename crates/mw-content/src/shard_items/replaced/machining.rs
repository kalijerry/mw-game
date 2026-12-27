//! 切屑回炉，以及滚动轴承用在哪。机床工序在 `data/machining_chem.json`。
//! 缺中间物品的精简内容不接。

use mw_items::{Catalog, DataError};

use super::super::balance::PROVISIONAL_PREFIX;
use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    // 车床只做单机配方，车下来的屑记在副产物里。
    (
        "turn_screw",
        "lathe_t1",
        ("turned_screw", 1),
        &[("rod_steel", 2)],
    ),
    (
        "turn_sleeve",
        "lathe_t1",
        ("sleeve_blank", 4),
        &[("plate_copper", 2)],
    ),
    ("turn_ring", "lathe_t1", ("bearing_ring", 8), &[("pipe", 2)]),
    (
        "turn_piston",
        "lathe_t1",
        ("piston_blank", 4),
        &[("rod_iron", 4)],
    ),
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
    // 配缸：不分组只能试着配，四对里废一对；卡规分好组，成批全能配上。
    (
        "fit_piston",
        "assembler",
        ("matched_piston", 3),
        &[("ground_piston", 4), ("cylinder_liner", 4)],
    ),
    (
        "sorted_fit_piston",
        "assembler",
        ("matched_piston", 16),
        &[
            ("ground_piston", 16),
            ("cylinder_liner", 16),
            ("limit_gauge", 1),
        ],
    ),
    // 照标准件装蒸汽机、水泵和机车：板料省，不用齿轮。
    (
        "steam_engine_t1_precision",
        "assembler",
        ("steam_engine_t1", 1),
        &[
            ("iron_plate", 8),
            ("matched_piston", 2),
            ("standard_shaft", 2),
            ("sleeve_bearing", 4),
            ("standard_flange", 4),
        ],
    ),
    (
        "water_pump_t1_precision",
        "assembler",
        ("water_pump_t1", 1),
        &[
            ("iron_plate", 6),
            ("matched_piston", 1),
            ("standard_shaft", 1),
            ("standard_flange", 4),
        ],
    ),
    (
        "rail_loco_steam_precision",
        "assembler",
        ("rail_loco_steam", 1),
        &[
            ("plate_brass", 16),
            ("firebrick", 16),
            ("matched_piston", 4),
            ("standard_shaft", 4),
            ("ball_bearing", 8),
            ("standard_flange", 8),
        ],
    ),
];

/// 车削的屑：`(配方编号, 物品键, 数量)`。
pub(super) fn byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    [
        ("turn_screw", "steel_chips"),
        ("turn_sleeve", "copper_chips"),
        ("turn_ring", "steel_chips"),
        ("turn_piston", "steel_chips"),
    ]
    .iter()
    .filter(|(_, chips)| exists(chips))
    .map(|&(id, chips)| (format!("{PROVISIONAL_PREFIX}{id}"), chips.to_string(), 1))
    .collect()
}

pub(super) fn add_machining(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    // 逐条看：轻量内容里没有机车时，其余照接。
    for row in ROWS {
        let (_, _, (out, _), inputs) = row;
        if exists(out) && inputs.iter().all(|(item, _)| exists(item)) {
            append_rows(catalog, std::slice::from_ref(row))?;
        }
    }
    Ok(())
}
