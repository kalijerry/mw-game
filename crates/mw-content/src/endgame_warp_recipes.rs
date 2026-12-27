//! 跃迁门（工业主线终点）物品、分段配方与主线必需终局缺口配方（暂定，待平衡）。
//!
//! 跃迁门核心与 4 个分段（结构/能源/控制/施工）设计为单人生存与自动代玩可达，
//! 与 `endgame_scale` 中的亿级至百亿级巨构声望核心分开；其余装饰与预留分片物品
//! 保持延后登记，不在本表引入空转占位配方。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// 跃迁门核心方块/物品键。
pub const WARP_GATE_CORE_KEY: &str = "warp_gate_core";

/// 跃迁门相关的全部物品行（追加于终局配方初始化末尾）。
const ITEMS: [(&str, &str, &str, u32, u32); 6] = [
    ("warp_gate_core", "跃迁门核心", "device", 64, 0x3E_A6_FF),
    (
        "warp_seg_structure",
        "跃迁门结构段",
        "material",
        16,
        0x98_A8_B8,
    ),
    ("warp_seg_power", "跃迁门能源段", "material", 16, 0xE6_A2_3C),
    (
        "warp_seg_control",
        "跃迁门控制段",
        "material",
        16,
        0x4E_C9_B0,
    ),
    (
        "warp_seg_assembly",
        "跃迁门施工段",
        "material",
        16,
        0xC5_86_C0,
    ),
    ("medal_warp_gate", "跃迁门勋章", "material", 1, 0xF5_D0_61),
];

/// 跃迁门核心与 4 个模块化分段配方（分段吃七档部件、星熔合金和四件组件，见 `endgame_warp_parts`）。
pub const WARP_GATE_RECIPES: &[(&str, u64, Inputs)] = &[
    (
        "warp_seg_structure",
        1,
        &[
            ("casing_t7", 2),
            ("stellar_alloy_ingot", 4),
            ("warp_truss", 1),
            ("warp_footing", 1),
            ("warp_ring_rail", 1),
            ("warp_window", 1),
        ],
    ),
    (
        "warp_seg_power",
        1,
        &[
            ("drive_t7", 2),
            ("stellar_alloy_ingot", 2),
            ("warp_bus", 1),
            ("warp_reserve", 1),
            ("warp_trickle", 1),
            ("warp_fuel_gland", 1),
        ],
    ),
    (
        "warp_seg_control",
        1,
        &[
            ("control_board_t7", 2),
            ("stellar_alloy_ingot", 2),
            ("warp_logic", 1),
            ("warp_field_board", 1),
            ("warp_console", 1),
            ("warp_solver", 1),
        ],
    ),
    (
        "warp_seg_assembly",
        1,
        &[
            ("actuator_t7", 2),
            ("casing_t7", 1),
            ("stellar_alloy_ingot", 2),
            ("warp_aligner", 1),
            ("warp_rigger", 1),
            ("warp_hauler", 1),
            ("warp_pusher", 1),
        ],
    ),
    (
        "warp_gate_core",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("drive_t5", 2),
            ("stellar_particle", 1),
        ],
    ),
];

/// 终局主线必需、此前在 `ENDGAME_GROUPS` 中缺配方的补齐清单：`(工位, 产出, 份数, 配料)`。
const GAP_RECIPES: &[(&str, &str, u64, Inputs)] = &[
    (
        "assembler",
        "bulk_packer",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 2),
        ],
    ),
    (
        "assembler",
        "dense_core_unsealer",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 1),
            ("actuator_t5", 2),
            ("drive_t5", 1),
        ],
    ),
    (
        "assembler",
        "bulk_capsule_t5",
        4,
        &[("plate_steel", 4), ("plate_aluminum", 2)],
    ),
    (
        "assembler",
        "bulk_capsule_t6",
        2,
        &[("bulk_capsule_t5", 2), ("plate_tungsten", 2)],
    ),
    (
        "assembler",
        "bulk_capsule_t7",
        2,
        &[("bulk_capsule_t6", 2), ("catalyst_alloy_plate", 2)],
    ),
    (
        "assembler",
        "catalyst_regen_agent",
        2,
        &[("catalyst_precursor_t6", 1), ("powder_sulfur", 2)],
    ),
    (
        "assembler",
        "catalyst_forge_energy_port_t7",
        1,
        &[("casing_t7", 2), ("drive_t7", 1)],
    ),
    (
        "crusher",
        "catalyst_alloy_dust",
        1,
        &[("catalyst_alloy_ingot", 1)],
    ),
    (
        "assembler",
        "catalyst_alloy_tiny_dust",
        4,
        &[("catalyst_alloy_dust", 1)],
    ),
    (
        "press",
        "catalyst_alloy_plate",
        1,
        &[("catalyst_alloy_ingot", 1)],
    ),
    (
        "lathe_t1",
        "catalyst_alloy_rod",
        2,
        &[("catalyst_alloy_ingot", 1)],
    ),
    (
        "wire_drawer_t1",
        "catalyst_alloy_wire",
        2,
        &[("catalyst_alloy_plate", 1)],
    ),
    (
        "assembler",
        "catalyst_alloy_gear",
        1,
        &[("catalyst_alloy_plate", 4)],
    ),
    (
        "former_t1",
        "catalyst_alloy_tube",
        1,
        &[("catalyst_alloy_plate", 2)],
    ),
];

/// 返回跃迁门相关物品 JSON 行。
pub(crate) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, category, max_stack, color)| {
            json!({
                "key": key,
                "name": name,
                "category": category,
                "max_stack": max_stack,
                "color": color,
            })
        })
        .chain(crate::endgame_warp_parts::item_rows())
        .collect()
}

/// 生成跃迁门与终局主线补齐配方行。
pub(crate) fn recipes() -> Vec<Value> {
    let warp_ms = assembled_cost(5).time_ms;
    let mut out: Vec<Value> = WARP_GATE_RECIPES
        .iter()
        .map(|&(made, count, inputs)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, n)| json!({"item": item, "count": n}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_warp_{made}"),
                "station": "assembler",
                "output": {"item": made, "count": count},
                "inputs": inputs,
                "time_ms": warp_ms,
                "energy": energy_for_time(warp_ms),
            })
        })
        .collect();
    out.extend(crate::endgame_warp_parts::recipes());
    let gap_ms = assembled_cost(6).time_ms;
    out.extend(GAP_RECIPES.iter().map(|&(station, made, count, inputs)| {
        let inputs: Vec<Value> = inputs
            .iter()
            .map(|&(item, n)| json!({"item": item, "count": n}))
            .collect();
        json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_gap_{made}"),
            "station": station,
            "output": {"item": made, "count": count},
            "inputs": inputs,
            "time_ms": gap_ms,
            "energy": energy_for_time(gap_ms),
        })
    }));
    out
}
