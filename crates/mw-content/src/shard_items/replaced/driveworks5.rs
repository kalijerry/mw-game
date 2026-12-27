//! 五档机壳、驱动件、执行件：焊接探伤、选配、跑合分级的装配一侧。
//! 焊接和跑合工序在 `data/topics/driveworks.json`，分级规则在 `precision` 登记表。
//! 四档做法没接上时整段不接。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    // 探伤不过的补一根焊料重焊。
    (
        "repair_case_t5",
        "assembler",
        ("welded_case_t5", 1),
        &[("flawed_case_t5", 1), ("rod_titanium", 1)],
    ),
    // 不分组只能试着配，四对废一对；卡规分好组全能配上。
    (
        "fit_gearset",
        "assembler",
        ("gearset_matched", 3),
        &[("gear_ground", 8), ("forging_steel", 1)],
    ),
    (
        "sorted_fit_gearset",
        "assembler",
        ("gearset_matched", 8),
        &[("gear_ground", 16), ("limit_gauge", 1)],
    ),
    (
        "gearbox_t5",
        "assembler",
        ("gearbox_t5", 1),
        &[
            ("housing_machined", 1),
            ("gearset_matched", 2),
            ("shaft_tempered", 2),
            ("ball_bearing", 4),
            ("rubber_gasket", 1),
        ],
    ),
    (
        "drive_blank_t5",
        "assembler",
        ("drive_blank_t5", 1),
        &[
            ("drive_t4", 1),
            ("motor_speed", 1),
            ("gearbox_t5", 1),
            ("coupling_t4", 1),
            ("brake_t4", 1),
        ],
    ),
    // 优级件当普通件用，不会卡住。
    (
        "downgrade_drive_t5",
        "assembler",
        ("drive_t5", 1),
        &[("drive_t5_prime", 1), ("rubber_gasket", 1)],
    ),
];

/// 执行件换成丝杠、导轨、限位的总装，顶掉只换杆和齿轮的那条。
const ACTUATOR: Row = (
    "part_actuator_t5",
    "component_line_controller_t5",
    ("actuator_t5", 4),
    &[
        ("actuator_t4", 4),
        ("lead_screw", 4),
        ("guide_rail", 8),
        ("shaft_tempered", 4),
        ("rod_titanium", 4),
        ("circuit", 2),
    ],
);

pub(super) fn add_driveworks5(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready =
        |(_, _, (out, _), inputs): &Row| exists(out) && inputs.iter().all(|(item, _)| exists(item));
    if !(ROWS.iter().all(ready) && ready(&ACTUATOR)) {
        return Ok(());
    }
    append_rows(catalog, ROWS)?;
    catalog.drop_recipe("shardm_line_actuator_t5");
    append_rows(catalog, &[ACTUATOR])
}
