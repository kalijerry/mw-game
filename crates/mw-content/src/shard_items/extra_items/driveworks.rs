//! 锻造、热处理和总装的中间物品。工序在 `data/topics/driveworks.json`，装配在 `replaced/driveworks.rs`。

/// 中间物品：键名、显示名与颜色。
pub(super) const ITEMS: &[(&str, &str, u32)] = &[
    ("hot_billet", "热坯", 0xE0_70_30),
    ("forging_die", "锻模", 0x60_64_6C),
    ("forging_steel", "钢锻件", 0x9C_A0_AC),
    ("forging_flash", "飞边", 0x74_6C_60),
    ("shaft_tempered", "调质轴", 0x7C_88_A0),
    ("gear_blank", "齿坯", 0x8C_90_98),
    ("gear_carburized", "渗碳齿轮", 0x54_58_60),
    ("gear_ground", "磨齿齿轮", 0xC4_CC_D8),
    ("gear_tempered", "调质齿坯", 0x70_7C_90),
    ("gear_hobbed", "滚齿齿轮", 0x98_9C_A4),
    ("housing_cast", "铸造箱体毛坯", 0xA8_AC_B0),
    ("housing_faced", "铣过面的箱体", 0xBC_C0_C4),
    ("housing_machined", "加工好的箱体", 0xD4_D8_DC),
    ("guide_rail", "导轨", 0xB8_C0_CC),
    ("gearbox_t4", "减速箱", 0x8C_98_B0),
    ("coupling_t4", "联轴器", 0xA0_94_84),
    ("brake_t4", "制动器", 0x90_60_50),
    ("welded_case_t5", "焊接钛箱体", 0xA8_B0_C8),
    ("flawed_case_t5", "探伤不过的箱体", 0x90_78_80),
    ("gearset_matched", "选配齿轮副", 0xD0_C8_A0),
    ("gearbox_t5", "精密减速箱", 0x70_88_B8),
    ("drive_blank_t5", "待跑合驱动件", 0x78_70_80),
    ("drive_t5_prime", "优级驱动件", 0x60_C0_D0),
];
