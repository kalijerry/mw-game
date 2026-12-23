//! 巨构的控制器：方块、物品和配方（数量暂定）。造型和蓝图在 `mw-structure`。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const CONTROLLERS: [Entry; 1] = [(
    "gyro_forge_controller",
    "三轴天仪控制器",
    &[
        ("catalyst_forge_controller", 4),
        ("control_board_t6", 16),
        ("drive_t6", 16),
    ],
)];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &CONTROLLERS,
    goods: &[],
    uses: &[],
};
