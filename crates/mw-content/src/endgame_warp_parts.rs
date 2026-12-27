//! 跃迁门的十六件组件（数值暂定）：四段各四件，每件用一座大厂的成品，再在专门的设备上加工一道。
//!
//! 装配机做的十件登记在这里；要浇注、镀层和灌液的六件在 `shell_chem.json`，键名以 `warp_` 开头。
//! 车、船、飞机的成品由载具包声明，这里引用不到，没有接。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(物品键, 名字, 颜色)`，每四件归一段，顺序同四个分段。
pub(crate) const PARTS: [(&str, &str, u32); 16] = [
    ("warp_truss", "门架桁段", 0x8C_98_A8),
    ("warp_footing", "减振门座", 0x9A_96_8C),
    ("warp_ring_rail", "导向环轨", 0xB8_C4_CC),
    ("warp_window", "镀银观察窗", 0xB4_DC_E8),
    ("warp_bus", "镀银主母排", 0xD0_8C_54),
    ("warp_reserve", "起动电池柜", 0x7C_B8_5C),
    ("warp_trickle", "常备光伏翼", 0x3C_68_B4),
    ("warp_fuel_gland", "燃料密封舱", 0xE0_A0_3C),
    ("warp_logic", "主控逻辑柜", 0x3C_A0_8C),
    ("warp_field_board", "场控板组", 0x4C_B0_6C),
    ("warp_console", "操作台", 0x5C_90_C8),
    ("warp_solver", "浸没解算柜", 0x4C_C0_D0),
    ("warp_aligner", "对准传感环", 0x8C_7C_D8),
    ("warp_rigger", "装校臂组", 0xC8_8C_3C),
    ("warp_hauler", "段件转运台", 0xA8_7C_54),
    ("warp_pusher", "就位推进组", 0xC0_5C_50),
];

const ASSEMBLED: [(&str, Inputs); 10] = [
    (
        "warp_ring_rail",
        &[("profile_aluminum", 32), ("plate_tungsten", 4)],
    ),
    (
        "warp_reserve",
        &[
            ("battery_pack_t2", 4),
            ("plate_aluminum", 8),
            ("cable_t5", 4),
        ],
    ),
    (
        "warp_trickle",
        &[("solar_panel_t3", 4), ("profile_aluminum", 8)],
    ),
    (
        "warp_logic",
        &[("ic_g4", 8), ("control_board_t3", 4), ("plate_aluminum", 4)],
    ),
    (
        "warp_console",
        &[
            ("display_panel_fine", 4),
            ("ic_g3", 4),
            ("plate_aluminum", 8),
        ],
    ),
    (
        "warp_aligner",
        &[("sensor_head", 4), ("ic_g3", 4), ("substrate_glass", 2)],
    ),
    ("warp_rigger", &[("robot_builder", 1), ("joint_module", 8)]),
    (
        "warp_hauler",
        &[
            ("robot_carrier", 1),
            ("servo_motor", 8),
            ("plate_steel", 16),
        ],
    ),
    (
        "warp_pusher",
        &[("rocket_carrier", 1), ("propellant_can", 4)],
    ),
    (
        "warp_fuel_gland",
        &[
            ("plate_rubber", 32),
            ("star_core_fuel", 2),
            ("casing_t5", 1),
        ],
    ),
];

/// 物品行。
pub(crate) fn item_rows() -> impl Iterator<Item = Value> {
    PARTS.into_iter().map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material", "max_stack": 16, "color": color})
    })
}

/// 装配机那十件的配方行。
pub(crate) fn recipes() -> impl Iterator<Item = Value> {
    let ms = assembled_cost(5).time_ms;
    ASSEMBLED.into_iter().map(move |(made, inputs)| {
        let inputs: Vec<Value> = inputs
            .iter()
            .map(|&(item, n)| json!({"item": item, "count": n}))
            .collect();
        json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_{made}"),
            "station": "assembler",
            "output": {"item": made, "count": 1},
            "inputs": inputs,
            "time_ms": ms,
            "energy": energy_for_time(ms),
        })
    })
}
