//! 电镀线的设备配方，以及镀件用在哪（暂定）。
//!
//! 槽子和行车只用钢、黄铜和三档电缆，不吃任何镀件，免得配方绕成环。

use serde_json::{json, Value};

use super::super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};

type Row = (&'static str, &'static [(&'static str, u32)]);

/// 镀槽要整流供电，带一块电路。
const fn bath(lining: &'static str) -> [(&'static str, u32); 4] {
    [
        ("plate_steel", 16),
        ("circuit", 2),
        ("cable_t3", 1),
        (lining, 4),
    ]
}

const ROWS: &[Row] = &[
    ("zinc_bath", &bath("brick")),
    ("nickel_bath", &bath("glass")),
    ("chrome_bath", &bath("plate_lead")),
    ("anodize_bath", &bath("plate_aluminum")),
    ("degrease_tank", &[("plate_steel", 8), ("pipe", 2)]),
    ("pickle_tank", &[("plate_steel", 8), ("plate_lead", 4)]),
    ("rinse_tank", &[("iron_plate", 8), ("pipe", 2)]),
    ("seal_tank", &[("plate_steel", 8), ("circuit", 1)]),
    (
        "rack_hoist",
        &[("rod_steel", 8), ("gear_brass", 4), ("circuit", 2)],
    ),
];

/// `key` 是电镀线的设备时给出它的装配配方。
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

/// 用得上镀件的设备另要的料：电解槽要耐碱的镀镍板，成形机要耐磨的镀铬辊。
pub(super) fn plated_parts(key: &str) -> Option<(&'static str, u32)> {
    match key {
        "electrolyzer_t4" => Some(("nickel_plated_plate", 4)),
        "former_t4" => Some(("chrome_roll", 2)),
        _ => None,
    }
}
