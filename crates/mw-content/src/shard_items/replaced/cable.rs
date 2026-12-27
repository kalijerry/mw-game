//! 电缆的来源（待平衡）：从蒸汽时代末起，接头要用黄铜板。
//!
//! 蒸汽时代只靠传动轴传力，电缆和首台燃料发电机一起开启电气时代。
//! 没有黄铜的精简内容仍用机器包自带的配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

use super::super::balance::PROVISIONAL_PREFIX;

/// 机器包自带的两条电缆配方：手搓与装配机。
const PLAIN: [&str; 2] = ["cable", "asm_cable"];
/// 装配机接一批的工时（毫秒）与能耗，与原配方相同。
const TIME_MS: u64 = 2000;
const ENERGY: u64 = 40;

pub(super) fn wait_for_brass(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    const NEEDED: [&str; 3] = ["plate_brass", "wire", "cable"];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Ok(());
    }
    for id in PLAIN {
        catalog.drop_recipe(id);
    }
    let by_hand = json!({"id": format!("{PROVISIONAL_PREFIX}cable"), "station": "hand",
        "shape": ["WB", "W "], "key": {"B": "plate_brass", "W": "wire"},
        "output": {"item": "cable", "count": 4}});
    let assembled = json!({"id": format!("{PROVISIONAL_PREFIX}asm_cable"),
        "station": "assembler", "output": {"item": "cable", "count": 2},
        "inputs": [{"item": "wire", "count": 3}, {"item": "plate_brass", "count": 1}],
        "time_ms": TIME_MS, "energy": ENERGY});
    catalog.append(
        r#"{"items":[]}"#,
        &json!({"recipes": [by_hand, assembled]}).to_string(),
    )
}
