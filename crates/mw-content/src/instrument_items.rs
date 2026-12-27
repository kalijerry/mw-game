//! 仪表和自动调节的设备（数量暂定）。规则在 `mw-instrument`。

use crate::whole_machines::{Entry, Good, Topic, Use};

const MACHINES: [Entry; 2] = [
    (
        "process_regulator",
        "过程调节器",
        &[("plate_aluminum", 4), ("control_board_t4", 1)],
    ),
    (
        "control_room_panel",
        "控制室面板",
        &[("plate_aluminum", 8), ("control_board_t4", 3)],
    ),
];

const GOODS: [Good; 0] = [];
const USES: [Use; 0] = [];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
