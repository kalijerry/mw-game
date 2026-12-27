//! 特种钢的坯和材。工序在 `data/topics/special_steel.json`。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 物品：键名、显示名与颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("bearing_billet", "轴承钢坯", 0x70_74_7C),
    ("bearing_steel", "轴承钢", 0xB8_C0_C8),
    ("pipeline_slab", "管线钢坯", 0x52_5A_66),
    ("pipeline_plate", "管线钢板", 0x8A_94_A2),
];

/// 追加物品表里还没有的特种钢物品。
pub(super) fn push_special_steel_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
) {
    for &(key, name, color) in ITEMS {
        if !is_known(key) && shell_keys.insert(key.to_owned()) {
            items.push(json!({"key": key, "name": name, "category": "material",
                "max_stack": super::super::DEFAULT_STACK, "color": color}));
        }
    }
}
