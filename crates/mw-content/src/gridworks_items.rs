//! 电网器材厂的设备、中间料和成品（数量暂定）。工序在厂房那一侧。
//!
//! 全部只用钢板、铜线和管子，不含芯片：区域电网是电气时代的大工程，器材不能反过来要更晚的东西。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 按钢板、铜线、管子的件数拼一台设备的配料。
const fn frame(plate: u32, wire: u32, pipe: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_steel", plate),
        ("wire_copper", wire),
        ("pipe", pipe),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 8] = [
    (
        "plant_terminal_gridworks",
        "电网器材厂终端",
        &frame(16, 16, 0),
    ),
    ("porcelain_mill_t4", "瓷泥磨", &frame(32, 16, 4)),
    ("porcelain_crusher_t4", "碎瓷磨", &frame(24, 16, 0)),
    ("porcelain_press_t4", "瓷件制坯机", &frame(24, 16, 4)),
    ("porcelain_dryer_t4", "瓷坯干燥窑", &frame(16, 8, 16)),
    ("porcelain_glazer_t4", "上釉机", &frame(16, 8, 8)),
    ("porcelain_kiln_t4", "瓷件烧成窑", &frame(32, 16, 16)),
    ("hipot_bench_t4", "耐压试验台", &frame(16, 48, 0)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 8] = [
    ("porcelain_body", "瓷泥", 0xc8_c0_b0),
    ("porcelain_green", "瓷湿坯", 0xb8_ac_9c),
    ("porcelain_dry", "干瓷坯", 0xd8_d0_c0),
    ("porcelain_glazed", "上釉瓷坯", 0x90_68_50),
    ("porcelain_fired", "待试瓷件", 0x78_48_30),
    ("porcelain_scrap", "碎瓷", 0x98_80_70),
    ("insulator_outdoor", "户外绝缘子串", 0x70_40_28),
    ("porcelain_bushing", "瓷套管", 0x84_50_34),
];

/// 用现成瓷件装变压器的省料做法：免去电路和电缆，金属也省四成左右；原做法保留。
const USES: [Use; 4] = [
    (
        "insulator_string",
        ("insulator_outdoor", 2),
        &[("insulator", 4), ("rod_steel", 2), ("concrete", 1)],
    ),
    (
        "bushing_set",
        ("porcelain_bushing", 2),
        &[("insulator_outdoor", 2), ("wire_copper", 8)],
    ),
    (
        "transformer_t4_porcelain",
        ("transformer_t4", 1),
        &[
            ("plate_aluminum", 6),
            ("gear_aluminum", 3),
            ("transformer_core", 1),
            ("winding_copper", 2),
            ("insulator_outdoor", 4),
        ],
    ),
    (
        "transformer_t5_porcelain",
        ("transformer_t5", 1),
        &[
            ("plate_titanium", 7),
            ("gear_titanium", 4),
            ("transformer_core", 1),
            ("winding_copper", 2),
            ("porcelain_bushing", 4),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
