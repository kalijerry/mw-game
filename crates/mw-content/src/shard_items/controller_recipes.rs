//! 工厂控制器、调度控制器和控制线缆的合成配方，接在分片物品之后；数值暂定。

use super::PROVISIONAL_PREFIX;
use serde_json::{json, Value};

pub(super) fn controller_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let needed = [
        "controller",
        "control_cable",
        "signal_wire",
        "iron_ingot",
        "chest",
    ];
    if !needed.iter().all(|key| exists(key)) {
        return Vec::new();
    }
    let mut out = vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}control_cable"), "station": "workbench",
        "shape": ["WIW"], "key": {"W": "signal_wire", "I": "iron_ingot"},
        "output": {"item": "control_cable", "count": 6}}),
        json!({"id": format!("{PROVISIONAL_PREFIX}controller"), "station": "workbench",
        "shape": ["IWI", "WCW", "IWI"],
        "key": {"I": "iron_ingot", "W": "signal_wire", "C": "chest"},
        "output": {"item": "controller", "count": 1}}),
    ];
    // 六档：在工厂控制器上加六档控制板、光模块和钨板。
    if [
        "dispatch_controller",
        "control_board_t6",
        "plate_tungsten",
        "optical_module",
    ]
    .iter()
    .all(|key| exists(key))
    {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}dispatch_controller"),
            "station": "workbench", "shape": ["PBP", "MCM", "PBP"],
            "key": {"P": "plate_tungsten", "B": "control_board_t6", "M": "optical_module",
                "C": "controller"},
            "output": {"item": "dispatch_controller", "count": 1}}),
        );
    }
    // 省电路的另一条路：两个排产处理器顶两个光模块。
    if exists("dispatch_controller") && exists("processor_schedule") && exists("plate_tungsten") {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}dispatch_controller_neural"),
            "station": "workbench", "shape": ["PBP", "MCM", "PBP"],
            "key": {"P": "plate_tungsten", "B": "control_board_t6", "M": "processor_schedule",
                "C": "controller"},
            "output": {"item": "dispatch_controller", "count": 1}}),
        );
    }
    out
}
