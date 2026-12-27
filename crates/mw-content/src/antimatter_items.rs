//! 反物质的设备（数量全部暂定）。打靶和磁阱的规则归 `mw-mod-antimatter`。

use crate::whole_machines::{parts_t6, Entry, Topic};

/// 编号、名字和配料。磁阱靠超导磁体兜住反物质。
const MACHINES: [Entry; 4] = [
    ("antimatter_target", "反物质打靶机", &parts_t6(32, 16, 8)),
    (
        "antimatter_trap_small",
        "小型磁阱",
        &[
            ("sc_magnet", 2),
            ("plate_tungsten", 8),
            ("control_board_t6", 2),
        ],
    ),
    (
        "antimatter_trap_large",
        "大型磁阱",
        &[
            ("sc_magnet", 8),
            ("plate_tungsten", 32),
            ("control_board_t6", 4),
        ],
    ),
    (
        "antimatter_dock",
        "反物质转运台",
        &[
            ("sc_magnet", 2),
            ("plate_tungsten", 16),
            ("control_board_t6", 2),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
