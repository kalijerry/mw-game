//! 硅钢、绕组和电机的单件工序。带流体或多产物的退火、冲片、漆包、浸漆、试车在
//! `data/motor_chem.json`。缺中间物品的精简内容不接这条链。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "ferrosilicon",
        "alloyer_t1",
        ("ferrosilicon", 4),
        &[("quartz", 2), ("iron_ore", 1), ("coke", 1)],
    ),
    (
        "silicon_steel_hot",
        "press",
        ("silicon_steel_hot", 1),
        &[("ingot_silicon_steel", 1)],
    ),
    (
        "silicon_sheet_thick",
        "press",
        ("silicon_sheet_thick", 2),
        &[("silicon_steel_hot", 1)],
    ),
    // 轧薄多走几道：同样的料片数多一半，时间和叠装用片也更多。
    (
        "silicon_sheet_thin",
        "former_t1",
        ("silicon_sheet_thin", 3),
        &[("silicon_steel_hot", 1)],
    ),
    (
        "remelt_silicon_scrap",
        "furnace_t2",
        ("ingot_silicon_steel", 1),
        &[("silicon_scrap", 4)],
    ),
    (
        "motor_core",
        "assembler",
        ("motor_core", 1),
        &[("stator_lamination", 4), ("rotor_lamination", 4)],
    ),
    (
        "motor_core_thin",
        "assembler",
        ("motor_core_thin", 1),
        &[("stator_lamination_thin", 8), ("rotor_lamination_thin", 8)],
    ),
    (
        "transformer_core",
        "assembler",
        ("transformer_core", 1),
        &[("silicon_sheet_oriented", 8), ("rod_steel", 2)],
    ),
    (
        "insulating_varnish",
        "assembler",
        ("insulating_varnish", 2),
        &[("resin", 2), ("powder_coal", 1)],
    ),
    (
        "heat_varnish",
        "assembler",
        ("heat_varnish", 2),
        &[("insulating_varnish", 2), ("quartz", 1)],
    ),
    (
        "silicone_varnish",
        "assembler",
        ("silicone_varnish", 2),
        &[("heat_varnish", 2), ("powder_silicon", 1)],
    ),
    (
        "coil_copper",
        "assembler",
        ("coil_copper", 1),
        &[("enameled_copper", 4)],
    ),
    // 铝线电阻大，同样的匝数要更粗的线。
    (
        "coil_aluminum",
        "assembler",
        ("coil_aluminum", 1),
        &[("enameled_aluminum", 6)],
    ),
    (
        "motor_bearing",
        "assembler",
        ("motor_bearing", 2),
        &[("rod_steel", 1), ("grinding_ball", 1)],
    ),
    (
        "motor_raw",
        "assembler",
        ("motor_raw", 1),
        &[
            ("motor_core", 1),
            ("winding_copper", 1),
            ("motor_bearing", 2),
            ("iron_plate", 2),
        ],
    ),
    // 铝绕组要大一号机座。
    (
        "motor_raw_aluminum",
        "assembler",
        ("motor_raw", 1),
        &[
            ("motor_core", 1),
            ("winding_aluminum", 1),
            ("motor_bearing", 2),
            ("iron_plate", 4),
        ],
    ),
    (
        "motor_hoist",
        "assembler",
        ("motor_hoist", 1),
        &[
            ("motor_constant", 1),
            ("winding_copper", 1),
            ("gear_brass", 4),
        ],
    ),
    (
        "motor_speed",
        "assembler",
        ("motor_speed", 1),
        &[("motor_constant", 1), ("vacuum_tube", 4), ("circuit", 1)],
    ),
    (
        "lifting_magnet",
        "assembler",
        ("lifting_magnet", 1),
        &[
            ("motor_hoist", 1),
            ("winding_copper", 2),
            ("plate_steel", 4),
        ],
    ),
];

/// 链头链尾不齐就整条不接。
pub(super) fn wind_motors(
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
