//! 机床车间的中间物品。配方在 `data/machining_chem.json` 和 `replaced/machining.rs`。

/// 中间物品：键名、显示名与颜色。
pub(super) const ITEMS: &[(&str, &str, u32)] = &[
    ("milled_bed", "铣过的床身", 0x8A_90_98),
    ("ground_bed", "磨平的床身", 0xC8_D0_D8),
    ("turned_screw", "车出的丝杠", 0x90_88_80),
    ("lead_screw", "精磨丝杠", 0xD8_D0_C0),
    ("gauge_block", "量块", 0xE8_EC_F0),
    ("sleeve_blank", "轴瓦坯", 0xC0_80_50),
    ("sleeve_bearing", "滑动轴承", 0xD8_98_60),
    ("bearing_ring", "轴承套圈", 0xA8_B0_B8),
    ("ball_bearing", "滚动轴承", 0xD0_D8_E0),
    ("standard_flange", "标准法兰", 0x98_A0_A8),
    ("standard_shaft", "标准键轴", 0xB0_B4_BC),
    ("steel_chips", "钢屑", 0x70_74_7C),
    ("copper_chips", "铜屑", 0xB0_6C_40),
    ("mixed_chips", "混合磨屑", 0x66_60_58),
    ("piston_blank", "活塞坯", 0x88_8C_94),
    ("ground_piston", "磨过的活塞", 0xC0_C8_D0),
    ("cylinder_liner", "缸套", 0x90_98_A8),
    ("limit_gauge", "卡规", 0xE0_D8_A0),
    ("matched_piston", "配好的缸塞副", 0xD0_C0_80),
];
