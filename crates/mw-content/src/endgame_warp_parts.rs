//! 跃迁门的二十件组件：四段各五件。每件由一座大厂的专用线做出来，工序写在工厂宿主的厂房对照表里，
//! 这里只登记物品。装配机不做它们。

use serde_json::{json, Value};

/// `(物品键, 名字, 颜色)`，每五件归一段，顺序同四个分段。
pub const GATE_PIECES: [(&str, &str, u32); 20] = [
    ("warp_truss", "门架桁段", 0x8C_98_A8),
    ("warp_footing", "减振门座", 0x9A_96_8C),
    ("warp_ring_rail", "导向环轨", 0xB8_C4_CC),
    ("warp_window", "镀银观察窗", 0xB4_DC_E8),
    ("warp_hull", "耐压舱段", 0x70_80_90),
    ("warp_bus", "镀银主母排", 0xD0_8C_54),
    ("warp_reserve", "起动电池柜", 0x7C_B8_5C),
    ("warp_trickle", "常备光伏翼", 0x3C_68_B4),
    ("warp_fuel_gland", "燃料密封舱", 0xE0_A0_3C),
    ("warp_cold", "超纯冷源橇", 0x8C_D0_E8),
    ("warp_logic", "主控逻辑柜", 0x3C_A0_8C),
    ("warp_field_board", "场控板组", 0x4C_B0_6C),
    ("warp_console", "操作台", 0x5C_90_C8),
    ("warp_solver", "浸没解算柜", 0x4C_C0_D0),
    ("warp_grating", "基准光栅", 0xC8_B4_E8),
    ("warp_aligner", "对准传感环", 0x8C_7C_D8),
    ("warp_rigger", "装校臂组", 0xC8_8C_3C),
    ("warp_hauler", "重载运输车组", 0xA8_7C_54),
    ("warp_pusher", "就位推进组", 0xC0_5C_50),
    ("warp_lifter", "高空吊装机组", 0xD8_C8_70),
];

/// 物品行。
pub(crate) fn item_rows() -> impl Iterator<Item = Value> {
    GATE_PIECES.into_iter().map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material", "max_stack": 16, "color": color})
    })
}
