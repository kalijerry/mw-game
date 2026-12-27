//! 催化炼制的手工规则配方：裂化催化剂由装配机用氧化铝和石英粉压出来。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 一次出的份数、工时（毫秒）与能耗。
const BATCH: u32 = 4;
const TIME_MS: u64 = 8000;
const ENERGY: u64 = 320;

/// 裂化催化剂配方；缺任何一种料或成品时不给。
pub(super) fn catalytic_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let keys = ["cracking_catalyst", "alumina", "powder_quartz"];
    if !keys.iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}cracking_catalyst"), "station": "assembler",
        "output": {"item": "cracking_catalyst", "count": BATCH},
        "inputs": [{"item": "alumina", "count": 2}, {"item": "powder_quartz", "count": 2}],
        "time_ms": TIME_MS, "energy": ENERGY}),
    ]
}
