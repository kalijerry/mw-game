//! 高温合金与单晶叶片的中间料；做法是带流体的机器配方，写在 `data/shell_chem.json`。

use serde_json::Value;

const ITEMS: &[(&str, &str, u32)] = &[
    ("nickel_master_alloy", "镍基母合金", 0x8E_93_86),
    ("superalloy_ingot", "高温合金锭", 0xA7_A0_92),
    ("wax_pattern", "叶片蜡模", 0xD9_B8_6C),
    ("ceramic_shell", "陶瓷型壳", 0xD8_D0_C0),
    ("cast_blade", "定向凝固叶坯", 0x9C_A4_AA),
    ("gating_scrap", "叶片废料", 0x70_6A_60),
    ("turbine_blade", "涂层燃机叶片", 0xE4_DC_C8),
];

pub(super) fn superalloy_item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            serde_json::json!({"key": key, "name": name, "category": "material",
                "max_stack": super::super::DEFAULT_STACK, "color": color})
        })
        .collect()
}
