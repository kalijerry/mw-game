//! 四档机壳、驱动件、执行件的锻造加总装做法，顶掉原来的一步升档。锻造和热处理工序在
//! `data/topics/driveworks.json`。缺中间物品的精简内容保持原样。

use mw_items::{Catalog, DataError};

use super::super::balance::PROVISIONAL_PREFIX;
use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "turn_gear_blank",
        "lathe_t1",
        ("gear_blank", 4),
        &[("forging_steel", 4)],
    ),
    // 自由锻：不要模具，一次一件。
    (
        "free_forge",
        "trip_hammer",
        ("forging_steel", 1),
        &[("hot_billet", 1)],
    ),
    (
        "remelt_forging_flash",
        "furnace_t2",
        ("ingot_steel", 1),
        &[("forging_flash", 4)],
    ),
    (
        "forging_die",
        "assembler",
        ("forging_die", 1),
        &[("plate_steel", 8), ("rod_steel", 4)],
    ),
    (
        "gearbox_t4",
        "assembler",
        ("gearbox_t4", 1),
        &[
            ("housing_machined", 1),
            ("gear_ground", 2),
            ("shaft_tempered", 2),
            ("ball_bearing", 4),
            ("rubber_gasket", 1),
        ],
    ),
    // 调质滚齿的齿轮快但不耐磨，一台要装两倍。
    (
        "gearbox_t4_hobbed",
        "assembler",
        ("gearbox_t4", 1),
        &[
            ("housing_machined", 1),
            ("gear_hobbed", 4),
            ("shaft_tempered", 2),
            ("ball_bearing", 4),
            ("rubber_gasket", 1),
        ],
    ),
    (
        "coupling_t4",
        "assembler",
        ("coupling_t4", 1),
        &[("forging_steel", 2), ("rubber_gasket", 1)],
    ),
    (
        "brake_t4",
        "assembler",
        ("brake_t4", 1),
        &[("forging_steel", 1), ("rubber_gasket", 2)],
    ),
];

/// 车齿坯掉的屑：`(配方编号, 物品键, 数量)`。
pub(super) fn byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    let id = format!("{PROVISIONAL_PREFIX}turn_gear_blank");
    let made = exists("gear_blank") && exists("forging_steel") && exists("steel_chips");
    let row = made.then(|| (id, "steel_chips".to_string(), 1));
    row.into_iter().collect()
}

/// 总装：`(顶掉的旧配方, 新配方)`。
const FINALS: [(&str, Row); 3] = [
    (
        "plate_casing_t4",
        (
            "part_casing_t4",
            "assembler",
            ("casing_t4", 1),
            &[
                ("casing_t3", 1),
                ("housing_machined", 1),
                ("plate_aluminum", 4),
                ("rubber_gasket", 2),
            ],
        ),
    ),
    (
        "die_cast_drive_t4",
        (
            "part_drive_t4",
            "assembler",
            ("drive_t4", 1),
            &[
                ("drive_t3", 1),
                ("motor_constant", 1),
                ("gearbox_t4", 1),
                ("coupling_t4", 1),
                ("brake_t4", 1),
                ("lubricating_grease", 1),
            ],
        ),
    ),
    (
        "shardm_line_actuator_t4",
        (
            "line_actuator_t4",
            "component_line_controller_t4",
            ("actuator_t4", 4),
            &[
                ("actuator_t3", 4),
                ("lead_screw", 4),
                ("guide_rail", 4),
                ("shaft_tempered", 4),
            ],
        ),
    ),
];

pub(super) fn add_driveworks(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready =
        |(_, _, (out, _), inputs): &Row| exists(out) && inputs.iter().all(|(item, _)| exists(item));
    // 三条总装要么一起换，要么都不换：中间件缺一样，下游就做不出。
    if !(ROWS.iter().all(ready) && FINALS.iter().all(|(_, row)| ready(row))) {
        return Ok(());
    }
    append_rows(catalog, ROWS)?;
    for (old, row) in &FINALS {
        catalog.drop_recipe(old);
        append_rows(catalog, std::slice::from_ref(row))?;
    }
    Ok(())
}
