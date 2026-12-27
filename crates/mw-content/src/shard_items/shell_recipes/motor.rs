//! 硅钢、绕组与电机链的设备配方（暂定）。
//!
//! 设备只用钢、黄铜和三档电缆：硅钢链要赶在四档变压器和驱动件之前做得出来。
//! 单机电机是装在机器旁的方块，不是机器，规则在 `mw-machine` 的 `cables/motor.rs`。

use serde_json::{json, Value};

use super::super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};

/// 一台三档设备的配料，末一项是它自己的部件。
const fn plain(part: &'static str, count: u32) -> [(&'static str, u32); 5] {
    [
        ("plate_brass", 8),
        ("gear_brass", 4),
        ("circuit", 2),
        ("cable_t3", 1),
        (part, count),
    ]
}

type Row = (&'static str, &'static [(&'static str, u32)]);

const ROWS: &[Row] = &[
    ("annealing_furnace", &plain("brick", 16)),
    ("lamination_punch", &plain("rod_steel", 8)),
    ("enamel_tower", &plain("pipe", 8)),
    ("vacuum_impregnator", &plain("plate_steel", 16)),
    ("motor_test_bench", &plain("iron_plate", 8)),
    ("magnetic_separator", &plain("wire", 32)),
    (
        "motor_unit",
        &[("motor_constant", 1), ("cable_t3", 1), ("iron_plate", 2)],
    ),
    (
        "motor_unit_low_loss",
        &[("motor_unit", 1), ("motor_core_thin", 1)],
    ),
    ("motor_unit_heat", &[("motor_unit", 1), ("winding_heat", 1)]),
    (
        "motor_unit_furnace",
        &[("motor_unit", 1), ("winding_silicone", 1)],
    ),
];

/// 电气时代起的变压器另要芯体：四、五档用电网器材厂试验过的整件，更高档还是铁芯加绕组。
pub(super) fn transformer_parts(key: &str, electric: bool) -> Vec<(&'static str, u32)> {
    match key {
        "transformer_t4" => vec![("transformer_unit", 1)],
        "transformer_t5" => vec![("transformer_unit", 2)],
        _ if electric && key.starts_with("transformer_t") => {
            vec![("transformer_core", 1), ("winding_copper", 2)]
        }
        _ => Vec::new(),
    }
}

/// `key` 是这条链的设备时给出它的装配配方。
pub(super) fn shell(key: &str) -> Option<Value> {
    let (_, inputs) = ROWS.iter().find(|r| r.0 == key)?;
    let time_ms = assembled_cost(3).time_ms;
    let inputs: Vec<_> = inputs
        .iter()
        .map(|&(item, count)| json!({"item": item, "count": count}))
        .collect();
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}
