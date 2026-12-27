//! 果树与特种树的产物：原木锯成木板，枫糖浆熬糖（数量暂定）。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// （产物，件数，原料）；单料配方，编号带上原料名以免重复。
const ROWS: &[(&str, u32, &str)] = &[
    ("plank", 4, "log_nut"),
    ("plank", 4, "log_citrus"),
    ("plank", 4, "log_maple"),
    ("plank", 4, "log_giant"),
    ("plank", 4, "log_fruit"),
    ("plank", 4, "log_frost"),
    ("plank", 4, "log_palm"),
    ("plank", 4, "log_resin"),
    ("sugar", 2, "syrup_maple"),
];

pub(super) fn orchard_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, _, from)| exists(out) && exists(from))
        .map(|&(out, count, from)| {
            json!({"id": format!("{PROVISIONAL_PREFIX}{out}_from_{from}"), "station": "workbench",
                "shape": ["L"], "key": {"L": from}, "output": {"item": out, "count": count}})
        })
        .collect()
}
