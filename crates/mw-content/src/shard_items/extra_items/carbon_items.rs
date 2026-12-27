//! 二氧化碳副产链的物品。工序在 `data/topics/carbon_dioxide.json`。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 追加物品表里还没有的干冰。
pub(super) fn push_carbon_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
) {
    let key = "dry_ice";
    if !is_known(key) && shell_keys.insert(key.to_owned()) {
        items.push(json!({"key": key, "name": "干冰", "category": "material",
            "max_stack": super::super::DEFAULT_STACK, "color": 0xD8_EC_F4}));
    }
}
