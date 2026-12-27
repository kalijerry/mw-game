//! 束流装置的方块（数量全部暂定）。束线怎么追归 `mw-mod-beam`，终端的工序在工厂宿主里。

use crate::whole_machines::{parts, parts_t6, Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 13] = [
    ("plant_terminal_beam", "束流大厅终端", &parts(16, 8, 6)),
    ("beam_source_proton", "质子源", &parts_t6(16, 4, 4)),
    ("beam_source_electron", "电子枪", &parts_t6(16, 4, 4)),
    ("beam_pipe", "束流真空管道", &parts(2, 0, 0)),
    ("beam_cavity", "加速腔", &parts_t6(8, 1, 1)),
    ("beam_quad", "聚焦磁铁", &parts_t6(6, 0, 1)),
    ("beam_bend_t1", "弯转磁铁", &parts_t6(8, 0, 1)),
    ("beam_bend_t2", "超导弯转磁铁", &parts_t6(16, 4, 2)),
    ("beam_junction", "束流岔口", &parts_t6(12, 4, 2)),
    ("beam_implanter", "离子注入终端", &parts_t6(16, 4, 4)),
    ("beam_lithography", "同步光曝光终端", &parts_t6(24, 8, 8)),
    ("beam_isotope", "同位素靶站", &parts_t6(24, 8, 4)),
    ("beam_radiography", "中子照相终端", &parts_t6(24, 8, 6)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
