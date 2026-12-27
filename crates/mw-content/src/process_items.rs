//! 工艺库和数据线：试产固化的卡经它们下发到机台（数量暂定）。规则在厂房那一侧。

use crate::whole_machines::{parts, Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 2] = [
    ("process_library", "工艺库", &parts(8, 4, 4)),
    ("data_line", "数据线", &parts(1, 0, 0)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
