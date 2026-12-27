//! 驱动件车间设备的装配配方（暂定）。做某档部件的设备只用更低档的件；五档的焊机和跑合台是可选的升级。

use serde_json::{json, Value};

use super::super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};

const MACHINES: &[(&str, &[(&str, u32)])] = &[
    (
        "forge_furnace_t3",
        &[("casing_t3", 1), ("brick", 16), ("iron_plate", 8)],
    ),
    (
        "die_press_t3",
        &[("casing_t3", 1), ("drive_t3", 2), ("plate_steel", 16)],
    ),
    (
        "heat_treat_t3",
        &[("casing_t3", 1), ("brick", 8), ("plate_steel", 8)],
    ),
    (
        "case_welder_t4",
        &[("casing_t4", 1), ("drive_t4", 1), ("plate_steel", 16)],
    ),
    (
        "case_welder_t5",
        &[("casing_t5", 1), ("actuator_t5", 2), ("circuit", 4)],
    ),
    (
        "run_in_bench_t4",
        &[("casing_t4", 1), ("drive_t4", 2), ("plate_steel", 8)],
    ),
    (
        "run_in_bench_t5",
        &[("casing_t5", 1), ("drive_t5", 2), ("circuit", 4)],
    ),
];

/// `key` 是锻造或热处理设备时给出它的装配配方。
pub(super) fn shell(key: &str) -> Option<Value> {
    let (_, inputs) = MACHINES.iter().find(|r| r.0 == key)?;
    let tier = if key.ends_with("t5") {
        5
    } else if key.ends_with("t4") {
        4
    } else {
        3
    };
    let time_ms = assembled_cost(tier).time_ms;
    let inputs: Vec<_> = (inputs.iter())
        .map(|&(item, count)| json!({"item": item, "count": count}))
        .collect();
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}
