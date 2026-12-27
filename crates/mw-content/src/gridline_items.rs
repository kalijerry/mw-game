//! 立线路用的方块：三种塔、出线间隔和间隔里的开关柜和主变（数量暂定）。导线算在塔和间隔的料里。
//!
//! 怎么摆才送得上电见 `mw-gridline`。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const BLOCKS: [Entry; 6] = [
    (
        "line_tower_straight_t4",
        "直线塔",
        &[("tower_kit_straight", 1), ("wire_copper", 32)],
    ),
    (
        "line_tower_corner_t4",
        "转角塔",
        &[("tower_kit_corner", 1), ("wire_copper", 32)],
    ),
    (
        "line_tower_terminal_t4",
        "终端塔",
        &[("tower_kit_terminal", 1), ("wire_copper", 32)],
    ),
    (
        "line_bay_t4",
        "出线间隔",
        &[("plate_steel", 16), ("wire_copper", 32), ("pipe", 8)],
    ),
    (
        "bay_switch_t4",
        "间隔开关柜",
        &[("switch_cabinet", 1), ("plate_steel", 4)],
    ),
    (
        "bay_transformer_t4",
        "间隔主变",
        &[("transformer_t4", 1), ("plate_steel", 8)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &BLOCKS,
    goods: &[],
    uses: &[],
};
