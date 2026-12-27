//! 稀土永磁设备：用磁钢电机的高效发电机（数值暂定）。同样的燃料比三档燃烧室多出约三分之一的电。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 1] = [(
    "generator_rare_earth_t3",
    "稀土永磁发电机",
    &[
        ("motor_rare_earth", 4),
        ("casing_t3", 4),
        ("control_board_t3", 2),
    ],
)];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
