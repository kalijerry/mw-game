//! 轨道舱段的地面总装（智能时代，数量暂定）：设备、舱壳各道的中间件和壁板配方。
//! 环焊、试压、找漏和补焊的工序在 `data/topics/orbital_works.json`。
//!
//! 四型舱段共用壁板和对接环焊成的舱壳，各型的专用件和装配仍在 `orbit_station_items.rs`。
//! 试压和热试验按固定比例出问题件：漏的找漏点，热裂的直接标出，都补焊后从试压重来。
//!
//! 内装两条路：通用内装舱用料多，先联试好放着，四型装配随时取用；专用内装省料，
//! 在联试台上照一种舱型直接装成，中途改不了型。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 5] = [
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
    (
        "stw_heat_chamber",
        "热试验舱",
        &[
            ("plate_titanium", 48),
            ("coil_copper", 8),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_fit_bay",
        "内装台",
        &[
            ("plate_titanium", 24),
            ("actuator_t6", 4),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_system_bench",
        "整舱联试台",
        &[
            ("plate_titanium", 24),
            ("ic_g3", 4),
            ("control_board_t6", 2),
        ],
    ),
];

/// 壁板、舱壳和内装的各个状态。
const GOODS: [Good; 12] = [
    ("station_panel", "舱段壁板", 0xb8_c4_d0),
    ("welded_shell", "环焊舱壳", 0x98_a4_b4),
    ("tight_shell", "气密舱壳", 0x78_b0_c8),
    ("leaky_shell", "漏气舱壳", 0xb0_70_60),
    ("marked_shell", "标漏舱壳", 0xd0_a0_50),
    ("heat_shell", "热验舱壳", 0xd0_88_70),
    ("pipe_run", "舱内管线束", 0x8c_b0_90),
    ("equipment_rack", "舱内设备架", 0x80_88_98),
    ("trim_panel", "舱内饰板", 0xd8_d0_b8),
    ("trim_scrap", "内饰边角料", 0x98_90_78),
    ("general_bay", "通用内装舱", 0x88_a8_78),
    ("proven_bay", "联试合格舱", 0x60_b8_88),
];

const USES: [Use; 4] = [
    (
        "station_panel",
        ("station_panel", 1),
        &[
            ("plate_titanium", 4),
            ("rod_titanium", 1),
            ("plate_rubber", 1),
        ],
    ),
    (
        "pipe_run",
        ("pipe_run", 1),
        &[("tube_titanium", 2), ("plate_rubber", 1)],
    ),
    (
        "equipment_rack",
        ("equipment_rack", 1),
        &[("plate_aluminum", 4), ("rod_titanium", 1)],
    ),
    (
        "trim_panel",
        ("trim_panel", 1),
        &[("plate_aluminum", 1), ("plate_rubber", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
