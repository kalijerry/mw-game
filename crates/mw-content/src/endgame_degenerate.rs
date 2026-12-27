//! 简并料链（暂定数值）：熔炼舱把煤致密核烧成炉灰，压缩机压实，装约束环成简并料，再绕七档超导线圈。
//! 超导线圈做储能塔的稳定器和七档能量口；不进跃迁门，免得通关必须建熔星炉。熔炼舱那一步在 `mw-mod-endgame-site` 的熔炼表里。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(物品键, 名字, 颜色)`。
const ITEMS: [(&str, &str, u32); 4] = [
    ("star_forge_ash", "熔星炉灰", 0x59_52_60),
    ("compressed_ash", "压实炉灰", 0x3A_34_44),
    ("confinement_ring", "约束环", 0x6E_D4_E8),
    ("degenerate_matter", "简并料", 0xC9_B8_FF),
];

/// `(工位, 产出, 份数, 配料)`。
type Step = (
    &'static str,
    &'static str,
    u64,
    &'static [(&'static str, u64)],
);
const STEPS: [Step; 6] = [
    (
        "dense_compressor",
        "compressed_ash",
        1,
        &[("star_forge_ash", 4)],
    ),
    (
        "assembler",
        "confinement_ring",
        1,
        &[("casing_t7", 1), ("catalyst_alloy_plate", 4)],
    ),
    (
        "assembler",
        "degenerate_matter",
        1,
        &[("compressed_ash", 4), ("confinement_ring", 1)],
    ),
    (
        "assembler",
        "superconductor_coil_t7",
        4,
        &[
            ("degenerate_matter", 1),
            ("stellar_alloy_ingot", 1),
            ("catalyst_alloy_wire", 4),
        ],
    ),
    (
        "assembler",
        "vault_stabilizer",
        1,
        &[("casing_t7", 2), ("superconductor_coil_t7", 2)],
    ),
    (
        "assembler",
        "vault_port_t7",
        1,
        &[
            ("casing_t7", 1),
            ("drive_t7", 1),
            ("superconductor_coil_t7", 4),
        ],
    ),
];

/// 物品行。
pub(crate) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            json!({"key": key, "name": name, "category": "material", "max_stack": 64,
                   "color": color})
        })
        .collect()
}

/// 配方行。
pub(crate) fn recipes() -> Vec<Value> {
    let ms = assembled_cost(6).time_ms;
    STEPS
        .iter()
        .map(|&(station, made, count, inputs)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, n)| json!({"item": item, "count": n}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_degenerate_{made}"),
                "station": station,
                "output": {"item": made, "count": count},
                "inputs": inputs,
                "time_ms": ms,
                "energy": energy_for_time(ms),
            })
        })
        .collect()
}
