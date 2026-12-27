//! 时代入口设备：装配配方里要上一时代大工程结给的工艺图纸。工序见 `data/era_device_chem.json`。
//! 轻量版不建大工程，同样的产物另有物品配方（`editions/light/recipes/eras.json`）。

use crate::whole_machines::{Entry, Topic};

const MACHINES: [Entry; 2] = [
    (
        "tungsten_reducer_t5",
        "钨还原炉",
        &[
            ("plate_titanium", 16),
            ("gear_titanium", 4),
            ("control_board_t5", 2),
            ("era_plan_smart", 1),
        ],
    ),
    (
        "platinum_furnace_t6",
        "铂熔炼炉",
        &[
            ("plate_tungsten", 16),
            ("gear_tungsten", 4),
            ("control_board_t6", 2),
            ("era_plan_beyond", 1),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
