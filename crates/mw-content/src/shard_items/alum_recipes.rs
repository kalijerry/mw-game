//! 铝厂的手工规则配方（暂定）：碱块由装配机拿石灰石和木炭烧制，供铝厂的溶出槽用。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 一次出的块数、工时（毫秒）与能耗。
const BATCH: u32 = 4;
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;

/// 碱块的配方；缺任何一种料或成品就不给。
pub(super) fn alum_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !["lye", "limestone", "charcoal"].iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}lye"), "station": "assembler",
        "output": {"item": "lye", "count": BATCH},
        "inputs": [{"item": "limestone", "count": 1}, {"item": "charcoal", "count": 1}],
        "time_ms": TIME_MS, "energy": ENERGY}),
    ]
}
