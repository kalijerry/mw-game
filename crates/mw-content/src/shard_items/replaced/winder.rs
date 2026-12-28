//! 电气时代的入口（待平衡）：电缆只在绕缆机上绕。
//!
//! 绕缆机靠传动轴带动，造它要一张电气时代工艺图纸。轻量版在 `mw-packs` 换回原来的三种做法。

use mw_items::{Catalog, DataError};
use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 挪到绕缆机上的三条旧做法：编号不变，轻量版按编号换回原样。
type Moved = (&'static str, Part, Part, u32);
type Part = (&'static str, u32);
const MOVED: [Moved; 3] = [
    ("cable", ("wire", 2), ("plate_brass", 1), 4),
    ("asm_cable", ("wire", 3), ("plate_brass", 1), 2),
    ("textile_cable_tape", ("wire", 3), ("insulating_tape", 1), 4),
];
/// 一批的工时（毫秒）与能耗，与原装配机配方相同。
const TIME_MS: u64 = 2000;
const ENERGY: u64 = 40;

pub(super) fn move_cable(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    const NEEDED: [&str; 4] = ["cable_winder", "plate_brass", "wire", "cable"];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Ok(());
    }
    let mut recipes: Vec<Value> = Vec::new();
    for (tag, a, b, out) in MOVED {
        if exists(b.0) {
            let id = format!("{PROVISIONAL_PREFIX}{tag}");
            catalog.drop_recipe(&id);
            recipes.push(wound(id, a, b, out));
        }
    }
    catalog.append(
        r#"{"items":[]}"#,
        &json!({ "recipes": recipes }).to_string(),
    )
}

fn wound(id: String, a: (&str, u32), b: (&str, u32), out: u32) -> Value {
    json!({"id": id, "station": "cable_winder", "output": {"item": "cable", "count": out},
        "inputs": [{"item": a.0, "count": a.1}, {"item": b.0, "count": b.1}],
        "time_ms": TIME_MS, "energy": ENERGY})
}
