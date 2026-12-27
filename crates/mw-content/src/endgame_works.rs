//! 全厂统筹的设备和跨维度胶囊（暂定数值）：统筹台、厂务口、打包器、拆包器和它们的半成品。
//! 规则在 `mw-works`，这里登记物品和装配配方。整条线是支线，跃迁门不吃它。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// 统筹台和厂务口的方块键；打包器和拆包器在终局分片里。
pub const WORKS_KEYS: [&str; 2] = ["works_desk", "works_gate"];

/// `(物品键, 名字, 大类, 颜色)`。
const ITEMS: [(&str, &str, &str, u32); 8] = [
    (WORKS_KEYS[0], "统筹台", "device", 0x5A_9E_D8),
    (WORKS_KEYS[1], "厂务口", "device", 0x6E_B0_C8),
    ("works_link_card", "厂务联络卡", "material", 0x6E_C8_B4),
    ("works_solver", "排程核", "material", 0x4E_86_E0),
    ("capsule_shell", "胶囊壳坯", "material", 0xB8_C4_CC),
    ("capsule_beacon", "胶囊信标", "material", 0xF0_B8_4E),
    ("launch_rail", "投送导轨", "material", 0x8A_94_C8),
    ("catch_ring", "接舱环", "material", 0x7A_C0_D0),
];

/// `(产出, 份数, 配料)`，都在装配机里做。
const STEPS: [(&str, u64, Inputs); 13] = [
    (
        "works_link_card",
        2,
        &[("control_board_t5", 1), ("vault_circuit_path", 2)],
    ),
    (
        "works_solver",
        1,
        &[
            ("control_board_t6", 1),
            ("vault_circuit_orch", 4),
            ("ic_g3", 2),
        ],
    ),
    (
        "works_desk",
        1,
        &[
            ("casing_t6", 2),
            ("works_solver", 1),
            ("works_link_card", 2),
            ("vault_term", 1),
        ],
    ),
    (
        "works_gate",
        2,
        &[
            ("casing_t5", 1),
            ("actuator_t5", 1),
            ("works_link_card", 1),
            ("vault_port_in", 1),
            ("vault_port_out", 1),
        ],
    ),
    (
        "launch_rail",
        1,
        &[("actuator_t6", 1), ("catalyst_alloy_wire", 4)],
    ),
    (
        "catch_ring",
        1,
        &[("casing_t5", 1), ("catalyst_alloy_wire", 4)],
    ),
    (
        "bulk_packer",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 2),
            ("launch_rail", 1),
        ],
    ),
    (
        "bulk_unpacker",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 1),
            ("catch_ring", 1),
        ],
    ),
    (
        "capsule_shell",
        4,
        &[("plate_steel", 4), ("plate_aluminum", 2)],
    ),
    (
        "capsule_beacon",
        4,
        &[("control_board_t4", 1), ("vault_circuit_path", 1)],
    ),
    (
        "bulk_capsule_t5",
        2,
        &[("capsule_shell", 2), ("capsule_beacon", 2)],
    ),
    (
        "bulk_capsule_t6",
        2,
        &[("bulk_capsule_t5", 2), ("plate_tungsten", 2)],
    ),
    (
        "bulk_capsule_t7",
        2,
        &[("bulk_capsule_t6", 2), ("catalyst_alloy_plate", 2)],
    ),
];

/// 物品行。
pub(crate) fn item_rows() -> Vec<Value> {
    let row = |&(key, name, category, color): &(&str, &str, &str, u32)| json!({"key": key, "name": name, "category": category, "max_stack": 64, "color": color});
    ITEMS.iter().map(row).collect()
}

/// 配方行。
pub(crate) fn recipes() -> Vec<Value> {
    let ms = assembled_cost(5).time_ms;
    let stack = |item: &str, n: u64| json!({"item": item, "count": n});
    STEPS
        .iter()
        .map(|&(made, count, inputs)| {
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_warp_{made}"),
                "station": "assembler",
                "output": stack(made, count),
                "inputs": inputs.iter().map(|&(i, n)| stack(i, n)).collect::<Vec<_>>(),
                "time_ms": ms,
                "energy": energy_for_time(ms),
            })
        })
        .collect()
}
