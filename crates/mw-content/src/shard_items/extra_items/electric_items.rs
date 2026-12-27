//! 电气时代铝、橡胶、真空管和不锈钢几条链的中间物品。配方在壳化工表和 `replaced/electric_process.rs`。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 中间物品：键名、显示名与颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("anode_block", "阳极块", 0x34_32_30),
    ("anode_butt", "残极", 0x55_4A_42),
    ("raw_rubber", "生胶", 0xB8_8A_46),
    ("carbon_black", "炭黑", 0x1E_1E_20),
    ("rubber_gasket", "橡胶垫圈", 0x2C_2A_2E),
    ("tube_bulb", "玻壳", 0xBF_DC_E4),
    ("tube_filament", "阴极丝", 0xB9_B4_A4),
    ("tube_unaged", "未老化管", 0x8F_A0_A8),
    ("ferrochrome", "铬铁", 0x7C_8A_96),
    ("ferronickel", "镍铁", 0x8A_8A_72),
    ("refining_slag", "精炼渣", 0x5E_58_50),
    ("stainless_strip", "不锈钢热带", 0x70_6A_68),
    ("annealed_strip", "退火钢带", 0x9A_A0_A8),
    ("heating_element", "电热元件", 0xC8_6A_3A),
    ("lubricating_grease", "润滑脂", 0xB8_96_40),
];

/// 追加物品表里还没有的中间物品。
pub(super) fn push_electric_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
) {
    for &(key, name, color) in ITEMS
        .iter()
        .chain(super::motor::ITEMS)
        .chain(super::plating::ITEMS)
        .chain(super::machining::ITEMS)
        .chain(super::driveworks::ITEMS)
    {
        if !is_known(key) && shell_keys.insert(key.to_owned()) {
            items.push(json!({"key": key, "name": name, "category": "material",
                "max_stack": super::super::DEFAULT_STACK, "color": color}));
        }
    }
}
