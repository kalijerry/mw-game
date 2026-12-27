//! 塑料牌号、固化配方和层压板的物品与去处（待平衡）。流体工序在 `data/plastic_grade_chem.json`，
//! 稀有气体和低温在 `data/rare_gas_chem.json`。
//!
//! 每种牌号有自己的去处：低密度薄膜压密封圈，高密度管代替铜板和钢板升级流体管与储罐，抗冲共聚外壳代替钢板做三级箱和背包电池，复合层压板代替铝板做三级单液库，耐热层压板做覆铜板和厂房过滤单元。编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 本块新增的物品行。
const ITEMS: &str = include_str!("../../../data/grade_items.json");

/// 追加到物品表的薄膜、管、外壳、预浸料和层压板。
pub(super) fn grade_item_rows() -> Vec<Value> {
    let data: Value = serde_json::from_str(ITEMS).unwrap_or_default();
    data["items"].as_array().cloned().unwrap_or_default()
}

/// 编号后缀、产物与件数、配料。
type Row = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 10] = [
    (
        "seal_ring_film",
        ("part_seal_ring", 4),
        &[("film_polyethylene", 1)],
    ),
    (
        "fluid_pipe_hdpe_t5",
        ("fluid_pipe_t5", 4),
        &[("fluid_pipe_t4", 4), ("pipe_polyethylene", 3)],
    ),
    (
        "tank_hdpe_t2",
        ("tank_t2", 1),
        &[("tank_t1", 1), ("pipe_polyethylene", 4)],
    ),
    (
        "chest_copolymer_t3",
        ("chest_t3", 1),
        &[("chest_t2", 1), ("shell_copolymer", 4)],
    ),
    (
        "battery_copolymer",
        ("suit_battery_t2", 1),
        &[("wire", 2), ("circuit", 1), ("shell_copolymer", 1)],
    ),
    (
        "board_composite",
        ("board_composite", 1),
        &[("prepreg_glass", 4)],
    ),
    (
        "mass_tank_composite_t3",
        ("mass_tank_t3", 1),
        &[("mass_tank_t2", 1), ("board_composite", 1)],
    ),
    (
        "board_composite_heat",
        ("board_composite_heat", 1),
        &[("glass_fiber_sheet", 2), ("epoxy_heat_resin", 1)],
    ),
    (
        "laminate_heat",
        ("pcb_laminate", 12),
        &[("board_composite_heat", 1), ("copper_plate", 2)],
    ),
    (
        "plant_filter_composite",
        ("plant_filter_t2", 1),
        &[("board_composite_heat", 1), ("gear_titanium", 1)],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn grade_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}grade_{key}"), "station": "assembler",
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
