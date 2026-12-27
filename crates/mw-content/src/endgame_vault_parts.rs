//! 储能塔部件（暂定数值）：外壳、稳定器、八个储能层和三到六档能量口，和报存量的信号口。塔的规则在 `mw-mod-endgame-site`。
//! 储能层逐层吃下一层。七档能量口吃超导线圈，在简并料链里（`endgame_degenerate`）。
//! 稳定器缺了塔就停止输入输出，所以只用五档件，不依赖熔星炉。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(产出, 配料)`，都在装配机上一次出一件。
type Part = (&'static str, &'static [(&'static str, u64)]);
const PARTS: [Part; 15] = [
    ("vault_shell", &[("casing_t5", 1), ("plate_steel", 4)]),
    ("vault_stabilizer", &[("casing_t5", 2), ("drive_t5", 2)]),
    ("vault_layer_t1", &[("casing_t3", 4), ("battery", 8)]),
    (
        "vault_layer_t2",
        &[("vault_layer_t1", 1), ("casing_t3", 4), ("battery", 8)],
    ),
    (
        "vault_layer_t3",
        &[("vault_layer_t2", 1), ("casing_t4", 4), ("battery", 16)],
    ),
    (
        "vault_layer_t4",
        &[("vault_layer_t3", 1), ("casing_t4", 4), ("battery", 16)],
    ),
    (
        "vault_layer_t5",
        &[("vault_layer_t4", 1), ("casing_t5", 4), ("battery", 32)],
    ),
    (
        "vault_layer_t6",
        &[("vault_layer_t5", 1), ("casing_t5", 4), ("battery", 32)],
    ),
    (
        "vault_layer_t7",
        &[("vault_layer_t6", 1), ("casing_t6", 4), ("battery", 64)],
    ),
    (
        "vault_layer_t8",
        &[("vault_layer_t7", 1), ("casing_t6", 4), ("battery", 64)],
    ),
    ("vault_port_t3", &[("casing_t3", 2), ("cable_t3", 4)]),
    ("vault_port_t4", &[("casing_t4", 2), ("cable_t4", 4)]),
    ("vault_port_t5", &[("casing_t5", 2), ("drive_t5", 1)]),
    ("vault_port_t6", &[("casing_t6", 2), ("drive_t6", 1)]),
    (
        "vault_signal_port",
        &[("casing_t4", 1), ("control_board_t4", 1)],
    ),
];

/// 配方行。
pub(crate) fn recipes() -> Vec<Value> {
    let ms = assembled_cost(5).time_ms;
    PARTS
        .iter()
        .map(|&(made, inputs)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, n)| json!({"item": item, "count": n}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_vault_{made}"),
                "station": "assembler",
                "output": {"item": made, "count": 1},
                "inputs": inputs,
                "time_ms": ms,
                "energy": energy_for_time(ms),
            })
        })
        .collect()
}
