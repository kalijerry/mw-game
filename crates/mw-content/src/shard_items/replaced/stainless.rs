//! 不锈钢与电热合金：铬铁、镍铁熔成粗钢水，脱碳后铸锭，热轧、退火、酸洗才得不锈钢板；
//! 镍铬丝绕成电热元件。一步合金和直接压板随之撤下。脱碳与酸洗在壳化工表。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "ferrochrome",
        "alloyer_t1",
        ("ferrochrome", 4),
        &[("ore_chromium", 3), ("coke", 1)],
    ),
    (
        "ferronickel",
        "alloyer_t1",
        ("ferronickel", 4),
        &[("nickel_ore", 3), ("coke", 1)],
    ),
    (
        "slag_chromium",
        "crusher",
        ("powder_chromium", 1),
        &[("refining_slag", 4)],
    ),
    (
        "stainless_strip",
        "press",
        ("stainless_strip", 1),
        &[("ingot_stainless", 1)],
    ),
    (
        "anneal_strip",
        "furnace_t2",
        ("annealed_strip", 2),
        &[("stainless_strip", 2)],
    ),
    (
        "heating_element",
        "assembler",
        ("heating_element", 1),
        &[("wire_nichrome", 4), ("brick", 2), ("iron_plate", 1)],
    ),
    // 石油塔要耐蚀塔壁和可分温的电热。
    (
        "shell_chem_controller_t4",
        "assembler",
        ("chem_controller_t4", 1),
        &[
            ("plate_stainless", 8),
            ("gear_aluminum", 5),
            ("circuit", 4),
            ("cable_t4", 1),
        ],
    ),
    (
        "shell_tower_controller_t4",
        "assembler",
        ("tower_controller_t4", 1),
        &[
            ("plate_stainless", 8),
            ("gear_aluminum", 5),
            ("circuit", 4),
            ("cable_t4", 1),
            ("heating_element", 2),
        ],
    ),
];

/// 被分步工序顶掉的旧配方。
const DROPPED: [&str; 6] = [
    "shardm_alloy_stainless",
    "shardm_foundry_alloy_stainless",
    "shardm_plate_stainless_183",
    "shardm_lab_ss_plate",
    "shardm_shell_tower_controller_t4",
    "shardm_shell_chem_controller_t4",
];

/// 缺任何一种料或成品的精简内容保持原样。
pub(super) fn refine_stainless(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready = ROWS
        .iter()
        .all(|(_, _, (out, _), inputs)| exists(out) && inputs.iter().all(|(item, _)| exists(item)));
    if !ready {
        return Ok(());
    }
    for id in DROPPED {
        catalog.drop_recipe(id);
    }
    append_rows(catalog, ROWS)
}
