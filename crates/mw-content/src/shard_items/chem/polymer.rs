//! 塑料、树脂的物品和它们的去处（待平衡）。流体工序在 `data/polymer_chem.json` 与 `data/air_chem.json`。
//!
//! 三种塑料各有去处：聚乙烯做绝缘包覆（电缆一次出两根，四档起橡胶照样要），聚丙烯耐腐蚀（代替铜板、铁板升级流体管），
//! 聚碳酸酯透明（代替玻璃做观察窗）。环氧加玻璃纤维压成玻纤板，压覆铜板比树脂板省一半铜。
//! 耐热膜进终局线圈的配方。编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 本块新增的物品行。
const ITEMS: &str = include_str!("../../../data/polymer_items.json");

/// 追加到物品表的塑料、树脂物品。
pub(super) fn polymer_item_rows() -> Vec<Value> {
    let data: Value = serde_json::from_str(ITEMS).unwrap_or_default();
    data["items"].as_array().cloned().unwrap_or_default()
}

/// 编号后缀、工位、产物与件数、配料。
type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 12] = [
    (
        "glass_fiber",
        "former_t1",
        ("glass_fiber", 4),
        &[("glass", 1)],
    ),
    (
        "glass_fiber_sheet",
        "assembler",
        ("glass_fiber_sheet", 2),
        &[("glass_fiber", 4), ("epoxy_resin", 1)],
    ),
    (
        "laminate_fiber",
        "assembler",
        ("pcb_laminate", 4),
        &[("glass_fiber_sheet", 1), ("copper_plate", 1)],
    ),
    (
        "cable_insulated_t3",
        "assembler",
        ("cable_t3", 2),
        &[("circuit", 3), ("cable_t2", 3), ("sheet_polyethylene", 2)],
    ),
    (
        "cable_insulated_t4",
        "assembler",
        ("cable_t4", 2),
        &[
            ("circuit", 4),
            ("cable_t3", 3),
            ("plate_rubber", 1),
            ("sheet_polyethylene", 2),
        ],
    ),
    (
        "cable_insulated_t5",
        "assembler",
        ("cable_t5", 2),
        &[("circuit", 5), ("cable_t4", 3), ("sheet_polyethylene", 2)],
    ),
    (
        "cable_insulated_t6",
        "assembler",
        ("cable_t6", 2),
        &[("circuit", 6), ("cable_t5", 3), ("sheet_polyethylene", 2)],
    ),
    (
        "fluid_pipe_lined_t3",
        "assembler",
        ("fluid_pipe_t3", 2),
        &[("fluid_pipe_t2", 2), ("tube_polypropylene", 1)],
    ),
    (
        "fluid_pipe_lined_t4",
        "assembler",
        ("fluid_pipe_t4", 2),
        &[("fluid_pipe_t3", 2), ("tube_polypropylene", 2)],
    ),
    (
        "shell_window_clear",
        "assembler",
        ("shell_window", 16),
        &[("pane_polycarbonate", 2), ("iron_plate", 2)],
    ),
    (
        "plant_glass_clear",
        "assembler",
        ("plant_glass", 24),
        &[("pane_polycarbonate", 3), ("iron_plate", 2)],
    ),
    (
        "yellowroom_window_clear",
        "assembler",
        ("yellowroom_window", 16),
        &[("pane_polycarbonate", 2), ("plate_titanium", 1)],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn polymer_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, _, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, station, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}polymer_{key}"), "station": station,
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
