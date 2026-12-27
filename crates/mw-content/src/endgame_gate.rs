//! 跃迁门工程的专用件（数值暂定）：七档柔轮、星熔轴承、星熔磁芯各走自己的工艺；
//! 复合陶瓷轻结构段；吊装中走样的分段怎么返工。要通液体和气体的几道在 `data/gate_chem.json`。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(物品键, 名字, 颜色)`。
const ITEMS: [(&str, &str, u32); 12] = [
    ("flexspline_blank", "柔轮旋压坯", 0x9C_A4_B0),
    ("flexspline", "渗氮柔轮", 0xC0_C8_D8),
    ("stellar_ring_blank", "星熔环坯", 0xE8_B4_70),
    ("stellar_ring_cryo", "深冷环坯", 0xA8_D8_F0),
    ("stellar_bearing", "星熔轴承", 0xF0_D0_88),
    ("stellar_ribbon", "星熔急冷带", 0xE0_90_60),
    ("stellar_core", "星熔磁芯", 0xF0_A0_58),
    ("warp_seg_structure_light", "跃迁门轻结构段", 0xD8_DC_E0),
    ("warp_seg_structure_rework", "走样的结构段", 0x80_70_68),
    ("warp_seg_power_rework", "走样的能源段", 0x90_70_48),
    ("warp_seg_control_rework", "走样的控制段", 0x48_78_70),
    ("warp_seg_assembly_rework", "走样的施工段", 0x78_60_78),
];

/// 返工一段：回装配机拆开，换掉走样的星熔件和一只机壳。
const REWORK: [(&str, &str, &str); 4] = [
    (
        "warp_seg_structure",
        "warp_seg_structure_rework",
        "stellar_bearing",
    ),
    ("warp_seg_power", "warp_seg_power_rework", "stellar_core"),
    (
        "warp_seg_control",
        "warp_seg_control_rework",
        "stellar_core",
    ),
    (
        "warp_seg_assembly",
        "warp_seg_assembly_rework",
        "stellar_bearing",
    ),
];

/// `(工位, 产出, 份数, 配料)`。
const STEPS: [(&str, &str, u64, Inputs); 4] = [
    (
        "forming_controller_t5",
        "flexspline_blank",
        2,
        &[("plate_platinum", 2)],
    ),
    (
        "forming_controller_t5",
        "stellar_ring_blank",
        2,
        &[("stellar_alloy_ingot", 1)],
    ),
    (
        "lathe_t1",
        "stellar_bearing",
        1,
        &[("stellar_ring_cryo", 2), ("lubricating_grease", 1)],
    ),
    // 轻结构段：陶瓷基板代替钨铂机壳，吊得快，点火时门要更多电。
    (
        "assembler",
        "warp_seg_structure_light",
        1,
        &[
            ("ceramic_substrate", 16),
            ("stellar_bearing", 2),
            ("warp_truss", 1),
            ("warp_footing", 1),
            ("warp_ring_rail", 1),
            ("warp_window", 1),
            ("warp_hull", 1),
        ],
    ),
];

/// 物品行。
pub(crate) fn item_rows() -> impl Iterator<Item = Value> {
    ITEMS.into_iter().map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material", "max_stack": 16, "color": color})
    })
}

fn row(id: String, station: &str, made: &str, count: u64, inputs: &[(&str, u64)]) -> Value {
    let ms = assembled_cost(5).time_ms;
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|&(item, n)| json!({"item": item, "count": n}))
        .collect();
    json!({
        "id": id,
        "station": station,
        "output": {"item": made, "count": count},
        "inputs": inputs,
        "time_ms": ms,
        "energy": energy_for_time(ms),
    })
}

/// 专用件、轻结构段和返工的配方行。
pub(crate) fn recipes() -> impl Iterator<Item = Value> {
    let made = STEPS.into_iter().map(|(station, made, n, inputs)| {
        let id = format!("{PROVISIONAL_PREFIX}gate_{made}");
        row(id, station, made, n, inputs)
    });
    let redone = REWORK.into_iter().map(|(segment, rework, part)| {
        let id = format!("{PROVISIONAL_PREFIX}gate_{rework}");
        let inputs = [(rework, 1), (part, 1), ("casing_t5", 1)];
        row(id, "assembler", segment, 1, &inputs)
    });
    made.chain(redone)
}
