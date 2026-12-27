//! 简并料链（暂定数值）：熔炼舱把煤致密核烧成炉灰，压缩机压实，引力压机按三级压成简并料。
//! 引力压机的配料、约束环和失稳规则在 `mw-mod-endgame-site`，这里登记物品和装配配方。
//!
//! 各级用途：一级出超导线芯，绕五、六档线圈，也做二级约束环；二级出致密晶块（锚桩、三级约束环）和七档线圈；
//! 三级做场缓冲器，断场能多撑十倍时间。七档线圈做储能塔的七档能量口。
//! 整条链是支线，不进跃迁门，免得通关必须建熔星炉。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// `(物品键, 名字, 大类, 颜色)`。
const ITEMS: [(&str, &str, &str, u32); 12] = [
    ("star_forge_ash", "熔星炉灰", "material", 0x59_52_60),
    ("compressed_ash", "压实炉灰", "material", 0x3A_34_44),
    ("confinement_ring", "约束环", "material", 0x6E_D4_E8),
    ("degenerate_matter", "简并料", "material", 0xC9_B8_FF),
    ("confinement_ring_t2", "致密约束环", "material", 0x5C_A8_F0),
    ("confinement_ring_t3", "临界约束环", "material", 0xF0_9A_5C),
    ("degenerate_matter_t2", "致密简并料", "material", 0x9A_7C_F5),
    ("degenerate_matter_t3", "临界简并料", "material", 0xF2_B8_FF),
    (GRAVITY_KEYS[0], "引力压机", "device", 0x6A_5A_C8),
    (GRAVITY_KEYS[1], "引力锚桩", "device", 0x7A_86_A8),
    (GRAVITY_KEYS[2], "致密引力锚桩", "device", 0x8A_6E_D8),
    (GRAVITY_KEYS[3], "场缓冲器", "device", 0x5C_C8_D8),
];

/// 引力加工的方块键：压机、两档锚桩、场缓冲器。
pub const GRAVITY_KEYS: [&str; 4] = [
    "gravity_press",
    "gravity_anchor",
    "gravity_anchor_t2",
    "field_buffer",
];

/// `(工位, 产出, 份数, 配料)`。
type Step = (
    &'static str,
    &'static str,
    u64,
    &'static [(&'static str, u64)],
);
const STEPS: [Step; 15] = [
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
        "gravity_press",
        1,
        &[
            ("casing_t7", 4),
            ("actuator_t7", 2),
            ("drive_t7", 2),
            ("control_board_t7", 1),
        ],
    ),
    (
        "assembler",
        "gravity_anchor",
        2,
        &[
            ("casing_t6", 1),
            ("actuator_t6", 1),
            ("stellar_alloy_ingot", 1),
        ],
    ),
    (
        "assembler",
        "superconductor_core",
        2,
        &[("degenerate_matter", 1), ("catalyst_alloy_wire", 2)],
    ),
    (
        "assembler",
        "superconductor_coil_t5",
        1,
        &[("superconductor_core", 1), ("cable_t5", 4)],
    ),
    (
        "assembler",
        "superconductor_coil_t6",
        1,
        &[("superconductor_core", 2), ("cable_t6", 4)],
    ),
    (
        "assembler",
        "confinement_ring_t2",
        1,
        &[
            ("casing_t7", 1),
            ("superconductor_core", 2),
            ("stellar_alloy_ingot", 1),
        ],
    ),
    (
        "assembler",
        "dense_lattice_ingot",
        2,
        &[("degenerate_matter_t2", 1), ("plate_tungsten", 4)],
    ),
    (
        "press",
        "dense_lattice_plate",
        1,
        &[("dense_lattice_ingot", 1)],
    ),
    (
        "assembler",
        "gravity_anchor_t2",
        1,
        &[
            ("gravity_anchor", 1),
            ("dense_lattice_plate", 2),
            ("superconductor_coil_t5", 1),
        ],
    ),
    (
        "assembler",
        "superconductor_coil_t7",
        4,
        &[
            ("degenerate_matter_t2", 1),
            ("stellar_alloy_ingot", 1),
            ("superconductor_core", 4),
        ],
    ),
    (
        "assembler",
        "confinement_ring_t3",
        1,
        &[
            ("casing_t7", 1),
            ("dense_lattice_plate", 4),
            ("superconductor_coil_t6", 1),
        ],
    ),
    (
        "assembler",
        "field_buffer",
        1,
        &[
            ("degenerate_matter_t3", 1),
            ("superconductor_coil_t6", 2),
            ("casing_t7", 2),
        ],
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
        .map(|&(key, name, category, color)| {
            json!({"key": key, "name": name, "category": category, "max_stack": 64,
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
