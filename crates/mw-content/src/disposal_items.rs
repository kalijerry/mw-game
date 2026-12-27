//! 火炬和废料处理炉两台设备：蒸汽时代就能造（配料暂定）。工序见 [`crate::disposal`]。

use crate::whole_machines::{Entry, Topic};

const MACHINES: [Entry; 2] = [
    (
        "flare_t3",
        "副产火炬",
        &[
            ("plate_steel", 8),
            ("gear_steel", 2),
            ("control_board_t3", 1),
        ],
    ),
    (
        "waste_disposer_t3",
        "废料处理炉",
        &[
            ("plate_steel", 16),
            ("gear_steel", 4),
            ("control_board_t3", 1),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
