//! 氟化工的物品和去处（待平衡）。流体工序在 `data/fluorine_chem.json`。
//!
//! 萤石加硫酸出氢氟酸，副产石膏拿去打混凝土。含氟衬板耐腐蚀：压密封圈、做密封管、给单液库做内衬。
//! 编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 本块新增的物品行。
const ITEMS: &str = include_str!("../../../data/fluorine_items.json");

/// 追加到物品表的石膏和衬板。
pub(super) fn fluorine_item_rows() -> Vec<Value> {
    let data: Value = serde_json::from_str(ITEMS).unwrap_or_default();
    data["items"].as_array().cloned().unwrap_or_default()
}

/// 编号后缀、产物与件数、配料。
type Row = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 4] = [
    (
        "concrete_gypsum",
        ("concrete", 4),
        &[("gypsum", 2), ("sand", 1), ("cobble", 1)],
    ),
    (
        "seal_ring_ptfe",
        ("part_seal_ring", 8),
        &[("sheet_ptfe", 1)],
    ),
    (
        "pipe_sealed_ptfe_t4",
        ("pipe_sealed_t4", 8),
        &[("pipe_t4", 8), ("sheet_ptfe", 1)],
    ),
    (
        "mass_tank_ptfe_t2",
        ("mass_tank_t2", 1),
        &[("mass_tank_t1", 1), ("sheet_ptfe", 4)],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn fluorine_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}fluorine_{key}"), "station": "assembler",
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
