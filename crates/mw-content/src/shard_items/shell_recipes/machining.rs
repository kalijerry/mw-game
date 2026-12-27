//! 铣床、钻床、磨床的装配配方（暂定）。一级机床手工件就能装；二级要一级机床磨出的
//! 床身和丝杠，机床的精度就这样一级级提上去。

use serde_json::{json, Value};

use super::super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};

const BASE: &[(&str, &[(&str, u32)])] = &[
    (
        "mill",
        &[("iron_plate", 8), ("gear_brass", 4), ("rod_steel", 2)],
    ),
    (
        "drill",
        &[("iron_plate", 6), ("gear_brass", 2), ("rod_steel", 4)],
    ),
    (
        "grinder",
        &[("iron_plate", 8), ("gear_brass", 2), ("grinding_ball", 4)],
    ),
];

/// `key` 是机床时给出它的装配配方。
pub(super) fn shell(key: &str) -> Option<Value> {
    let (kind, grade) = key.split_once("_g")?;
    let (_, inputs) = BASE.iter().find(|r| r.0 == kind)?;
    let precise: &[(&str, u32)] = match grade {
        "1" => &[],
        "2" => &[("ground_bed", 1), ("lead_screw", 1)],
        _ => return None,
    };
    let time_ms = assembled_cost(1).time_ms;
    let inputs: Vec<_> = (inputs.iter().chain(precise))
        .map(|&(item, count)| json!({"item": item, "count": count}))
        .collect();
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}
