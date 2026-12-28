//! 跃迁门工程的专用件（数值暂定）：七档柔轮、星熔轴承、星熔磁芯各走自己的工艺；
//! 要通液体和气体的几道在 `data/gate_chem.json`；扇区件见 `endgame_warp_sectors`。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::component_recipes::actuator_t7_line;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(物品键, 名字, 颜色)`。
const ITEMS: [(&str, &str, u32); 7] = [
    ("flexspline_blank", "柔轮旋压坯", 0x9C_A4_B0),
    ("flexspline", "渗氮柔轮", 0xC0_C8_D8),
    ("stellar_ring_blank", "星熔环坯", 0xE8_B4_70),
    ("stellar_ring_cryo", "深冷环坯", 0xA8_D8_F0),
    ("stellar_bearing", "星熔轴承", 0xF0_D0_88),
    ("stellar_ribbon", "星熔急冷带", 0xE0_90_60),
    ("stellar_core", "星熔磁芯", 0xF0_A0_58),
];

/// `(工位, 产出, 份数, 配料)`。
const STEPS: [(&str, &str, u64, Inputs); 3] = [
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

/// 专用件的配方行。
pub(crate) fn recipes() -> impl Iterator<Item = Value> {
    STEPS
        .into_iter()
        .map(|(station, made, n, inputs)| {
            let id = format!("{PROVISIONAL_PREFIX}gate_{made}");
            row(id, station, made, n, inputs)
        })
        .chain(std::iter::once(actuator_t7_line()))
}
