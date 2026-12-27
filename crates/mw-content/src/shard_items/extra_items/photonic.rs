//! 光子芯片与光模块的中间料；做法是带流体的机器配方，写在 `data/shell_chem.json`。

use serde_json::Value;

const ITEMS: &[(&str, &str, u32)] = &[
    ("fiber_preform", "光纤预制棒", 0xCF_E4_EA),
    ("optical_fiber", "光纤", 0xA8_DE_F0),
    ("waveguide_blank", "波导晶片", 0xB6_C8_D6),
    ("waveguide_chip", "光波导芯片", 0x6F_A8_C9),
    ("laser_source", "激光源", 0xD0_5A_5A),
    ("optical_module", "光模块", 0x4F_B8_A8),
    ("optical_scrap", "光模块废件", 0x6A_70_72),
];

pub(super) fn photonic_item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            serde_json::json!({"key": key, "name": name, "category": "material",
                "max_stack": super::super::DEFAULT_STACK, "color": color})
        })
        .collect()
}
