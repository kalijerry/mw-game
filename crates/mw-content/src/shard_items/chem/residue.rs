//! 残油、焦油和沥青这一块的物品与单产物配方（待平衡）。流体工序在 `data/residue_chem.json`。
//!
//! 沥青做防水卷材（屋面板多出）、铺地坪（划线地板）和路面；掺塑料边角的改性路面更快、出得更多；大麦、黑麦可以整株切成秸秆拿去发酵。编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 本块新增的物品行。
const ITEMS: &str = include_str!("../../../data/residue_items.json");

/// 追加到物品表的萘、沥青料和防水卷材。
pub(super) fn residue_item_rows() -> Vec<Value> {
    let data: Value = serde_json::from_str(ITEMS).unwrap_or_default();
    data["items"].as_array().cloned().unwrap_or_default()
}

/// 编号后缀、产物与件数、配料。
type Row = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 8] = [
    ("straw_barley", ("straw", 8), &[("produce_barley", 4)]),
    ("straw_rye", ("straw", 8), &[("produce_rye", 4)]),
    (
        "waterproof_felt",
        ("waterproof_felt", 4),
        &[("asphalt", 2), ("cloth", 1)],
    ),
    (
        "plant_roof_sealed",
        ("plant_roof", 24),
        &[("waterproof_felt", 2), ("iron_plate", 4)],
    ),
    (
        "stripe_floor_asphalt",
        ("stripe_floor", 16),
        &[("asphalt", 4), ("sand", 4)],
    ),
    (
        "asphalt_road",
        ("asphalt_road", 8),
        &[("asphalt", 2), ("gravel", 6)],
    ),
    (
        "modified_road",
        ("modified_road", 16),
        &[("asphalt", 2), ("plastic_scrap", 4), ("gravel", 6)],
    ),
    (
        "cargo_liner",
        ("cargo_liner", 2),
        &[
            ("polyimide_film", 1),
            ("prepreg_glass", 1),
            ("sheet_polyethylene", 2),
        ],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn residue_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}residue_{key}"), "station": "assembler",
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
