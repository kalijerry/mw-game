//! 蒸汽时代的水汽设备（数量暂定）：软水、高压锅炉、减温减压和蒸汽烘干。工序在 `data/steam_water.json`。
//!
//! 烘干和蒸养排出的冷凝水要接走或接回锅炉，堵住就停机，所以管线怎么走影响厂房布置。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 4] = [
    (
        "water_softener",
        "软水器",
        &[("iron_plate", 16), ("pipe", 8), ("brick", 8)],
    ),
    (
        "hp_boiler",
        "高压锅炉",
        &[("firebrick", 24), ("plate_brass", 24), ("pipe", 8)],
    ),
    (
        "reducing_station",
        "减温减压阀组",
        &[("plate_brass", 8), ("gear_brass", 4), ("pipe", 8)],
    ),
    (
        "steam_dryer",
        "蒸汽烘房",
        &[("brick", 24), ("iron_plate", 8), ("pipe", 8)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
