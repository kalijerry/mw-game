//! 致密核多步链的三台设备：分级压机、约束烧结炉、去应力炉。用料数量全部暂定。

use crate::whole_machines::{parts, Entry, Topic};

/// 两台设备和压机旁的去应力炉。
const MACHINES: [Entry; 3] = [
    ("dense_press", "分级压机", &parts(24, 12, 4)),
    ("constraint_furnace", "约束烧结炉", &parts(20, 4, 6)),
    ("relief_oven", "去应力炉", &parts(8, 2, 1)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
