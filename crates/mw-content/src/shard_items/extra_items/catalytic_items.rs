//! 催化裂化的催化剂三态：新剂、再生热剂、积炭剂。流体与工序在 `data/topics/catalytic.json`。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 物品：键名、显示名与颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("cracking_catalyst", "裂化催化剂", 0xD8_C8_8A),
    ("hot_cracking_catalyst", "再生热催化剂", 0xD8_7A_3A),
    ("coked_cracking_catalyst", "积炭催化剂", 0x3A_36_34),
];

/// 追加物品表里还没有的催化炼制物品。
pub(super) fn push_catalytic_items(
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
