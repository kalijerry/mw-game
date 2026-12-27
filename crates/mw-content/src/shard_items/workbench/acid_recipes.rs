//! 酸与硝化线在物品侧的部分（暂定）：硝化中间体，以及拿它配炸药的工作台做法。
//! 化工控制器上的流体配方在 `data/acid_chem.json`。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 硝化中间体的物品行。
pub(in crate::shard_items) fn acid_item_rows() -> Vec<Value> {
    vec![
        json!({"key": "nitro_compound", "name": "硝化中间体", "category": "material",
        "max_stack": super::super::DEFAULT_STACK, "color": 0xD8_B0_60}),
    ]
}

/// 硝化中间体配炸药；缺任何一种料或成品时不给。
pub(super) fn acid_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !["nitro_compound", "sand", "tnt"].iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}tnt_nitro"), "station": "workbench",
        "shape": ["SNS", "NSN", "SNS"], "key": {"S": "sand", "N": "nitro_compound"},
        "output": {"item": "tnt", "count": 8}}),
    ]
}
