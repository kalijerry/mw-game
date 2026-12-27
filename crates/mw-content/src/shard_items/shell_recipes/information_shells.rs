//! 五档主要机器的统一造价（待平衡）：机壳、控制板、驱动件加钛板，走组件线。
//!
//! 只管有行为的机器和多方块控制器。端口、外壳、结构件仍按钛板钛齿轮算，避免环段一类
//! 成片的部件把组件用量放大几十倍。晶圆厂和封装厂的设备在 `building_recipes`，只用基础
//! 电路，造芯片的机器不会先要芯片。

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::super::balance::press_line::{press_line_part, STAND_PERCENT};
use super::super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};

const TIER: u8 = 5;
const PARTS: [&str; 4] = [
    "casing_t5",
    "control_board_t5",
    "drive_t5",
    "plate_titanium",
];

/// `key` 是五档主要机器且组件齐全时给出它的装配配方。`mapped` 是有行为映射的方块。
pub(super) fn information_machine(
    key: &str,
    tier: u8,
    mapped: &BTreeSet<String>,
    exists: &impl Fn(&str) -> bool,
) -> Option<Value> {
    let controller = key.contains("_controller_");
    let port = key.starts_with("port_");
    if tier != TIER
        || port
        || !(controller || mapped.contains(key))
        || !PARTS.iter().all(|k| exists(k))
    {
        return None;
    }
    // 多方块控制器要两块控制板。
    let boards = if controller { 2 } else { 1 };
    let inputs = PARTS.map(|item| {
        let count = if item == "control_board_t5" {
            boards
        } else {
            1
        };
        json!({"item": item, "count": count})
    });
    let time_ms = assembled_cost(TIER).time_ms;
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}

/// 五档压板机是压板线的主机架，造价同一台加装机架，不从四档压板机升级。
pub(super) fn line_stand(key: &str) -> Option<Value> {
    let inputs = (key == "press_t5").then(|| press_line_part(STAND_PERCENT))?;
    let time_ms = assembled_cost(5).time_ms;
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1},
        "inputs": inputs.map(|(item, count)| json!({"item": item, "count": count})),
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}
