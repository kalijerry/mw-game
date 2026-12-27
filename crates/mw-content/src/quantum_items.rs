//! 量子机的方块（数量全部暂定）。规则在 `mw-quantum`，站点在 `mw-mod-quantum`。

use crate::whole_machines::{parts_t6, parts_t7, Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 5] = [
    ("quantum_cabinet", "量子控制柜", &parts_t7(24, 4, 8)),
    ("quantum_annealer", "专用求解柜", &parts_t6(16, 4, 6)),
    (
        "dilution_stage",
        "稀释制冷级",
        &[
            ("pipe_sealed_t6", 2),
            ("plate_gold", 4),
            ("tube_copper", 8),
            ("polyimide_film", 4),
        ],
    ),
    (
        "chip_mount",
        "芯片座",
        &[
            ("plate_gold", 2),
            ("tube_copper", 4),
            ("control_board_t5", 1),
        ],
    ),
    (
        "mu_panel",
        "电磁屏蔽板",
        &[("plate_nickel", 6), ("plate_steel", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
