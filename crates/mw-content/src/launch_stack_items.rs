//! 站段发射前的总装（智能时代，数量暂定）：整流罩、电子舱、上面级涡轮泵和发射窗口排批。
//! 各道工序在 `data/topics/launch_stack.json`。
//!
//! 运载火箭的箭体和发动机仍在火箭厂做；完整版装舱段时，这里的几条线和火箭汇到一起
//! （配料在 `orbit_station_items.rs`）。电子舱试验按固定比例出故障件，返修后再试。
//! 排批台单订一个窗口号快但费料，整批订四个省一半料、要等得久。轻量版一步装配。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 4] = [
    (
        "stw_fairing_jig",
        "整流罩合模台",
        &[
            ("plate_titanium", 32),
            ("actuator_t6", 2),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_avionics_bench",
        "电子舱装调台",
        &[
            ("plate_aluminum", 24),
            ("ic_g3", 4),
            ("control_board_t6", 2),
        ],
    ),
    (
        "stw_pump_rig",
        "涡轮泵装配架",
        &[
            ("plate_titanium", 32),
            ("drive_t6", 2),
            ("control_board_t6", 1),
        ],
    ),
    (
        "stw_window_desk",
        "发射排程台",
        &[
            ("plate_aluminum", 16),
            ("ic_g3", 2),
            ("control_board_t6", 1),
        ],
    ),
];

/// 总装前的各件。
const GOODS: [Good; 6] = [
    ("payload_fairing", "载荷整流罩", 0xe8_e8_f0),
    ("avionics_raw", "待试电子舱", 0x80_90_70),
    ("avionics_bay", "合格电子舱", 0x60_c0_a0),
    ("avionics_fault", "故障电子舱", 0xc0_70_50),
    ("upper_turbopump", "上面级涡轮泵", 0xb0_a0_90),
    ("launch_slot", "发射窗口号", 0xe0_c0_60),
];

const USES: [Use; 0] = [];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
