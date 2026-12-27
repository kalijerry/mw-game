//! 油井的钻头、泥浆和套管。配方在 `replaced/well_drilling.rs` 与壳化工表。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 物品：键名、显示名与颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("well_bit_soft", "软地层钻头", 0x8A_8F_96),
    ("well_bit_medium", "中硬地层钻头", 0x6E_7C_8C),
    ("well_bit_hard", "硬地层钻头", 0x4A_52_60),
    ("well_mud_light", "轻钻井泥浆", 0x9C_7A_54),
    ("well_mud_heavy", "重钻井泥浆", 0x5E_48_34),
    ("well_casing", "油井套管", 0x7A_70_68),
    ("well_gauge", "井位勘测表", 0xC8_A8_3A),
];

/// 追加物品表里还没有的钻井物品。
pub(super) fn push_well_items(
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
