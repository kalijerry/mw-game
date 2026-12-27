//! 传动总装厂的终端和设备（数量暂定）。工序在厂房那一侧，料都用单机工序的现成物品。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 按机壳、驱动件、钢板的件数拼一台设备的配料；只用三、四档的件。
const fn frame(casing: u32, drive: u32, plate: u32) -> [(&'static str, u32); 3] {
    [
        ("casing_t4", casing),
        ("drive_t3", drive),
        ("plate_steel", plate),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 8] = [
    (
        "plant_terminal_driveline",
        "传动总装厂终端",
        &frame(1, 1, 16),
    ),
    ("dl_billet_furnace_t4", "连续加热炉", &frame(2, 1, 32)),
    ("dl_forge_press_t4", "模锻压力线", &frame(4, 4, 64)),
    ("dl_temper_line_t4", "调质生产线", &frame(2, 2, 32)),
    ("dl_gear_center_t4", "齿轮加工中心", &frame(3, 4, 32)),
    ("dl_box_cell_t4", "减速箱装配岛", &frame(2, 2, 16)),
    ("dl_drive_line_t4", "驱动件总装线", &frame(2, 4, 32)),
    ("dl_run_in_t4", "跑合试验线", &frame(2, 4, 16)),
];

const GOODS: [Good; 0] = [];
const USES: [Use; 0] = [];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
