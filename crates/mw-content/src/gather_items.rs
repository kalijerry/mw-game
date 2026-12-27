//! 油田地面集输的三种设备（数量暂定）。布局规则在 `mw_fluidfield::gathering`。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 3] = [
    (
        "oil_gathering_station",
        "集油站",
        &[
            ("plate_steel", 32),
            ("fluid_pipe_t3", 12),
            ("control_board_t3", 2),
        ],
    ),
    (
        "oil_pump_station",
        "管线泵站",
        &[
            ("plate_steel", 8),
            ("water_pump_t3", 1),
            ("fluid_pipe_t3", 4),
        ],
    ),
    (
        "water_injection_station",
        "注水站",
        &[
            ("plate_steel", 24),
            ("water_pump_t3", 2),
            ("fluid_pipe_t3", 8),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
