//! 特种钢成品的用处：轴承钢多出一倍轴承，管线钢板多出一倍油井套管。原来的做法照旧。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;
/// 压板机按每秒 20 单位耗电。
const PRESS_ENERGY: u64 = 80;

/// 特种钢的下游配方；缺任何一种料或成品的那条不给。
pub(super) fn special_steel_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    if ["motor_bearing", "bearing_steel", "grinding_ball"]
        .iter()
        .all(|k| exists(k))
    {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}motor_bearing_clean"), "station": "assembler",
            "output": {"item": "motor_bearing", "count": 4},
            "inputs": [{"item": "bearing_steel", "count": 1}, {"item": "grinding_ball", "count": 1}],
            "time_ms": TIME_MS, "energy": ENERGY}),
        );
    }
    if ["well_casing", "pipeline_plate"].iter().all(|k| exists(k)) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}well_casing_pipeline"), "station": "press",
            "output": {"item": "well_casing", "count": 4},
            "inputs": [{"item": "pipeline_plate", "count": 1}],
            "time_ms": TIME_MS, "energy": PRESS_ENERGY}),
        );
    }
    out
}
