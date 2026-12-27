//! 电镀废水沉下来的污泥回炉成锭。带流体的镀覆、配槽液和废水处理在
//! `data/plating_chem.json`。缺中间物品的精简内容不接这条链。

use mw_items::{Catalog, DataError};

use super::electric_process::{append_rows, Row};

const ROWS: &[Row] = &[
    (
        "smelt_chrome_sludge",
        "furnace_t2",
        ("ingot_chromium", 1),
        &[("chrome_sludge", 4)],
    ),
    (
        "smelt_nickel_sludge",
        "furnace_t2",
        ("ingot_nickel", 1),
        &[("nickel_sludge", 4)],
    ),
];

pub(super) fn smelt_sludge(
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
