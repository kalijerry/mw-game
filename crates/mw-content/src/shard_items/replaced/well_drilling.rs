//! 钻井用料和勘测表的装配配方。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "well_bit_soft",
        "assembler",
        ("well_bit_soft", 4),
        &[("plate_steel", 2), ("powder_quartz", 2)],
    ),
    (
        "well_bit_medium",
        "assembler",
        ("well_bit_medium", 4),
        &[("plate_steel", 3), ("plate_stainless", 1)],
    ),
    (
        "well_bit_hard",
        "assembler",
        ("well_bit_hard", 4),
        &[("plate_stainless", 3), ("powder_quartz", 4)],
    ),
    (
        "well_mud_light",
        "assembler",
        ("well_mud_light", 2),
        &[("powder_clay", 3)],
    ),
    // 炼铁炉渣当加重料。
    (
        "well_mud_heavy",
        "assembler",
        ("well_mud_heavy", 2),
        &[("well_mud_light", 2), ("slag", 2)],
    ),
    (
        "well_casing",
        "press",
        ("well_casing", 2),
        &[("plate_steel", 1)],
    ),
    (
        "well_gauge",
        "assembler",
        ("well_gauge", 1),
        &[("plate_steel", 2), ("copper_plate", 2)],
    ),
];

/// 精简内容缺任一料时整组不接。
pub(super) fn add_drilling(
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
