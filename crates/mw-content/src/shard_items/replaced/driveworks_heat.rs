//! 锻造定等级、耐磨轴和焊接箱体：和原做法并存的几条取舍路线。
//! 热处理和焊接工序在 `data/topics/driveworks.json`，焊缝探伤分级在 `precision` 登记表。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    // 锻件再镦拔一遍，锻比高，才经得起渗碳。
    (
        "upset_forge",
        "trip_hammer",
        ("forging_upset", 1),
        &[("forging_steel", 2)],
    ),
    // 过烧的坯子没法再锻，只能回炉，折一件钢。
    (
        "remelt_overburnt",
        "furnace_t2",
        ("ingot_steel", 3),
        &[("billet_overburnt", 4)],
    ),
    // 探伤不过的箱体补焊一道。
    (
        "repair_weldment",
        "assembler",
        ("housing_weldment", 1),
        &[("flawed_weldment", 1), ("rod_steel", 1)],
    ),
    // 耐磨轴一台减速箱只要一根。
    (
        "gearbox_t4_hardened",
        "assembler",
        ("gearbox_t4", 1),
        &[
            ("housing_machined", 1),
            ("gear_ground", 2),
            ("shaft_hardened", 1),
            ("ball_bearing", 4),
            ("rubber_gasket", 1),
        ],
    ),
    (
        "line_actuator_t4_hard",
        "component_line_controller_t4",
        ("actuator_t4", 4),
        &[
            ("actuator_t3", 4),
            ("lead_screw", 4),
            ("guide_rail", 4),
            ("shaft_hardened", 2),
        ],
    ),
];

/// 四档做法没接上的精简内容里整段不接。
pub(super) fn add_driveworks_heat(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready =
        |(_, _, (out, _), inputs): &Row| exists(out) && inputs.iter().all(|(item, _)| exists(item));
    if !ROWS.iter().all(ready) {
        return Ok(());
    }
    append_rows(catalog, ROWS)
}
