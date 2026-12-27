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
const MACHINES: [Entry; 15] = [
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
    ("xfmr_oil_purifier_t4", "变压器油精制罐", &frame(24, 8, 16)),
    ("xfmr_oil_filter_t4", "滤油机", &frame(16, 16, 16)),
    ("xfmr_tank_welder_t4", "油箱焊接台", &frame(32, 16, 4)),
    ("xfmr_stacker_t4", "器身装配台", &frame(32, 24, 0)),
    ("xfmr_dryer_t4", "真空干燥罐", &frame(32, 16, 24)),
    ("xfmr_filler_t4", "真空注油机", &frame(24, 16, 24)),
    ("xfmr_test_bench_t4", "变压器试验台", &frame(16, 48, 0)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 12] = [
    ("porcelain_body", "瓷泥", 0xc8_c0_b0),
    ("porcelain_green", "瓷湿坯", 0xb8_ac_9c),
    ("porcelain_dry", "干瓷坯", 0xd8_d0_c0),
    ("porcelain_glazed", "上釉瓷坯", 0x90_68_50),
    ("porcelain_fired", "待试瓷件", 0x78_48_30),
    ("porcelain_scrap", "碎瓷", 0x98_80_70),
    ("insulator_hv", "户外绝缘子串", 0x70_40_28),
    ("bushing_hv", "瓷套管", 0x84_50_34),
    ("transformer_tank", "变压器油箱", 0x60_6c_70),
    ("transformer_active_wet", "受潮器身", 0x8c_74_54),
    ("transformer_active", "干燥器身", 0xa8_88_5c),
    ("transformer_filled", "注油变压器芯体", 0x6c_70_48),
];

/// 装配机里的做法：瓷件装成串和套管，试验过的变压器芯体进四、五档变压器的装配（见 `shard_items`）。
const USES: [Use; 2] = [
    (
        "insulator_string",
        ("insulator_hv", 2),
        &[("insulator", 4), ("rod_steel", 2), ("concrete", 1)],
    ),
    (
        "bushing_set",
        ("bushing_hv", 2),
        &[("insulator_hv", 2), ("wire_copper", 8)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
