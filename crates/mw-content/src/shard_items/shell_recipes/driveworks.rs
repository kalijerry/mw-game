//! 锻造和热处理设备的装配配方（暂定）。只用三档及以下的件，先有它们才做得出四档部件。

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
];

/// `key` 是锻造或热处理设备时给出它的装配配方。
pub(super) fn shell(key: &str) -> Option<Value> {
    let (_, inputs) = MACHINES.iter().find(|r| r.0 == key)?;
    let time_ms = assembled_cost(3).time_ms;
    let inputs: Vec<_> = (inputs.iter())
        .map(|&(item, count)| json!({"item": item, "count": count}))
        .collect();
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}
