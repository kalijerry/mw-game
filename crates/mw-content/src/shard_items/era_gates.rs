//! 时代入口：下一时代第一台绕不开的设备要用一张工艺图纸，图纸由时代工程结给。
//!
//! 只有完整版这样；轻量版在 `mw-packs` 的 `editions/light/recipes/eras.json` 里换回不要图纸的做法。

use serde_json::{json, Value};

/// 四张工艺图纸：键、中文名、颜色。
const PLANS: [(&str, &str, u32); 4] = [
    ("era_plan_electric", "电气时代工艺图纸", 0xb0_70_30),
    ("era_plan_info", "信息时代工艺图纸", 0x38_70_b0),
    ("era_plan_smart", "智能时代工艺图纸", 0x70_48_a8),
    ("era_plan_beyond", "超越时代工艺图纸", 0xb0_88_30),
];

/// 图纸的物品行。
pub(super) fn item_rows() -> impl Iterator<Item = Value> {
    PLANS.iter().map(|&(key, name, color)| {
        json!({"key": key, "name": name, "category": "material",
               "max_stack": super::DEFAULT_STACK, "color": color})
    })
}

/// `(设备, 图纸)`。绕缆机是工作台摆法，图纸直接写在它的摆法里。
const ERA_GATES: &[(&str, &str)] = &[
    // 三档光刻机都要：只挡五档的话，更高档的光刻机能绕过去。
    ("wafer_stepper_t5", "era_plan_info"),
    ("wafer_stepper_t6", "era_plan_info"),
    ("wafer_stepper_t7", "era_plan_info"),
    // 七档执行件只在七档组件线上做。
    ("component_line_controller_t7", "era_plan_beyond"),
];

/// 给入口设备的装配配方加上图纸。
pub(super) fn apply(recipes: &mut [Value], exists: &impl Fn(&str) -> bool) {
    for r in recipes.iter_mut() {
        for &(machine, plan) in ERA_GATES {
            if r["output"]["item"] != machine || !exists(plan) {
                continue;
            }
            if let Some(inputs) = r["inputs"].as_array_mut() {
                inputs.push(json!({"item": plan, "count": 1}));
            }
        }
    }
}
