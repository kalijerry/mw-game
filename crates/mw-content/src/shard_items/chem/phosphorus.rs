//! 磷化工的物品和配方（暂定）。流体工序在 `data/topics/phosphorus.json`。
//!
//! 磷灰石破碎后浮选出精矿。磷铁回高炉、炉渣和石膏接现有用处；阻燃剂让四档电缆少费料。
//! 编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;
use super::super::DEFAULT_STACK;

/// 物品键、中文名和颜色。
const ITEMS: [(&str, &str, u32); 6] = [
    ("apatite_powder", "磷矿粉", 0x7fb8a8),
    ("apatite_concentrate", "磷精矿", 0x8ccf7a),
    ("dry_apatite", "干磷精矿", 0xd8ecd8),
    ("ferrophosphorus", "磷铁", 0x6c7480),
    ("sodium_phosphate", "磷酸钠防垢剂", 0xa8d0f0),
    ("flame_retardant", "磷系阻燃剂", 0xf0b8c0),
];

pub(super) fn phosphorus_item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            json!({"key": key, "name": name, "category": "material",
                "max_stack": DEFAULT_STACK, "color": color})
        })
        .collect()
}

/// 编号后缀、工位、产物与件数、配料。
type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 3] = [
    (
        "crush_apatite",
        "crusher",
        ("apatite_powder", 2),
        &[("ore_apatite", 1)],
    ),
    (
        "float_apatite",
        "flotation_t3",
        ("apatite_concentrate", 4),
        &[("apatite_powder", 8), ("flotation_reagent", 1)],
    ),
    (
        "cable_t4_retardant",
        "assembler",
        ("cable_t4", 2),
        &[
            ("cable_t3", 3),
            ("circuit", 6),
            ("plate_rubber", 1),
            ("flame_retardant", 2),
        ],
    ),
];

/// 缺任何一样料或产物没登记的那一条跳过。
pub(super) fn phosphorus_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, _, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, station, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}phos_{key}"), "station": station,
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": 6000, "energy": 120})
        })
        .collect()
}
