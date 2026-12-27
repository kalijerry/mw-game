//! 农场管理器、它的两种分区模块和两种温室模块（配方暂定）。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// （产物，三格宽的摆法，每个字母对应的料）。
type Row = (
    &'static str,
    &'static [&'static str],
    &'static [(char, &'static str)],
);

const ROWS: &[Row] = &[
    (
        "farm_manager_t2",
        &["IBI", "ICI", "III"],
        &[
            ('I', "iron_plate"),
            ('B', "control_board_t2"),
            ('C', "casing_t2"),
        ],
    ),
    (
        "farm_module_crop_t2",
        &["PPP", "IBI"],
        &[
            ('P', "plank"),
            ('I', "iron_plate"),
            ('B', "control_board_t1"),
        ],
    ),
    (
        "farm_module_tree_t2",
        &["S S", "IBI"],
        &[('S', "log"), ('I', "iron_plate"), ('B', "control_board_t1")],
    ),
    (
        "greenhouse_module_growth_t3",
        &["LLL", "GBG"],
        &[
            ('L', "ceiling_lamp"),
            ('G', "glass"),
            ('B', "control_board_t3"),
        ],
    ),
    (
        "greenhouse_module_harvest_t4",
        &["ABA", "III"],
        &[
            ('A', "actuator_t3"),
            ('B', "control_board_t3"),
            ('I', "iron_plate"),
        ],
    ),
];

pub(super) fn farm_module_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, _, key)| exists(out) && key.iter().all(|(_, item)| exists(item)))
        .map(|&(out, shape, key)| {
            let key: serde_json::Map<String, Value> = key
                .iter()
                .map(|&(c, item)| (c.to_string(), json!(item)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}{out}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": 1}})
        })
        .collect()
}
