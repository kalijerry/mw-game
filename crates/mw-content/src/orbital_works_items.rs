//! 轨道舱段的地面总装（智能时代，数量暂定）：设备、舱壳各道的中间件和壁板配方。
//! 环焊、试压、找漏和补焊的工序在 `data/topics/orbital_works.json`。
//!
//! 四型舱段共用壁板和对接环焊成的舱壳，各型的专用件和装配仍在 `orbit_station_items.rs`。
//! 试压和热试验按固定比例出问题件：漏的找漏点，热裂的直接标出，都补焊后从试压重来。
//!
//! 内装由三种机器人分工：搬运坞配料、内装台拧紧、布线坞接线，三道工时一比三比二，
//! 坞按这个比例摆才不空等；坞挨着充电换具架快四分之一。
//!
//! 内装两条路：通用内装舱用料多，先联试好放着，四型装配随时取用；专用内装省料，
//! 在联试台上照一种舱型直接装成，中途改不了型。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 8] = [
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
            ("robot_fastener", 1),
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
    (
        "stw_haul_dock",
        "搬运机器人坞",
        &[
            ("plate_titanium", 16),
            ("robot_carrier", 1),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_wire_dock",
        "布线机器人坞",
        &[
            ("plate_titanium", 16),
            ("robot_wirer", 1),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_tool_rack",
        "充电换具架",
        &[
            ("plate_titanium", 8),
            ("battery_pack_t2", 2),
            ("drive_t6", 1),
        ],
    ),
];

/// 壁板、舱壳、内装和机器人班组的各件。
const GOODS: [Good; 19] = [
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
    ("general_kit", "通用内装配料盘", 0x90_a0_60),
    ("lean_kit", "专用内装配料盘", 0xb8_a0_60),
    ("bolted_general", "通用拧固舱", 0x70_90_a8),
    ("bolted_lean", "专用拧固舱", 0x90_80_b0),
    ("lean_bay", "专用内装舱", 0xa8_b8_90),
    ("robot_fastener", "拧紧机器人", 0xe0_80_40),
    ("robot_wirer", "布线机器人", 0x50_a0_d0),
];

const USES: [Use; 6] = [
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
    (
        "robot_fastener",
        ("robot_fastener", 1),
        &[
            ("joint_module", 4),
            ("gear_ground", 4),
            ("shaft_tempered", 2),
            ("ic_g2_prime", 1),
        ],
    ),
    (
        "robot_wirer",
        ("robot_wirer", 1),
        &[
            ("joint_module", 3),
            ("shaft_tempered", 2),
            ("ic_g2_prime", 2),
            ("wire_gold", 4),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
