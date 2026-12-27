//! 轨道舱段的地面总装（智能时代，数量暂定）：设备、舱壳各道的中间件和壁板配方。
//! 环焊、试压、找漏和补焊的工序在 `data/topics/orbital_works.json`。
//!
//! 四型舱段共用壁板和对接环焊成的舱壳，各自的内装和装配仍在 `orbit_station_items.rs`。
//! 试压按固定比例出漏件：漏件先找出漏点，补焊后回到试压。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 2] = [
    (
        "stw_ring_welder",
        "舱段环焊机",
        &[
            ("plate_titanium", 32),
            ("drive_t6", 2),
            ("control_board_t6", 2),
        ],
    ),
    (
        "stw_leak_chamber",
        "气密试验舱",
        &[
            ("plate_titanium", 48),
            ("casing_t6", 2),
            ("control_board_t6", 1),
        ],
    ),
];

/// 壁板和舱壳的各个状态。
const GOODS: [Good; 5] = [
    ("station_panel", "舱段壁板", 0xb8_c4_d0),
    ("welded_shell", "环焊舱壳", 0x98_a4_b4),
    ("tight_shell", "气密舱壳", 0x78_b0_c8),
    ("leaky_shell", "漏气舱壳", 0xb0_70_60),
    ("marked_shell", "标漏舱壳", 0xd0_a0_50),
];

const USES: [Use; 1] = [(
    "station_panel",
    ("station_panel", 1),
    &[
        ("plate_titanium", 4),
        ("rod_titanium", 1),
        ("plate_rubber", 1),
    ],
)];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
