//! 开关与铁塔车间的设备、中间料和成品（数量暂定）。工序在厂房那一侧。
//!
//! 和电网器材厂一样不含芯片：保护继电器是电磁式的。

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
const MACHINES: [Entry; 10] = [
    (
        "plant_terminal_switchyard",
        "开关与铁塔车间终端",
        &frame(16, 16, 0),
    ),
    ("angle_mill_t4", "角钢轧机", &frame(32, 16, 0)),
    ("angle_punch_t4", "角钢冲孔机", &frame(32, 16, 4)),
    ("angle_pickler_t4", "角钢酸洗槽", &frame(16, 8, 24)),
    ("galvanize_bath_t4", "热镀锌锅", &frame(40, 16, 8)),
    ("breaker_bench_t4", "断路器装配台", &frame(24, 24, 0)),
    ("instr_winder_t4", "互感器绕制机", &frame(16, 48, 0)),
    ("relay_bench_t4", "继电器装配台", &frame(16, 32, 0)),
    ("cabinet_bench_t4", "开关柜合装台", &frame(32, 24, 4)),
    ("cabinet_test_t4", "开关柜合闸试验台", &frame(16, 48, 0)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 14] = [
    ("angle_blank", "角钢料", 0x7c_84_8c),
    ("angle_punched", "冲孔角钢", 0x70_78_80),
    ("angle_pickled", "酸洗角钢", 0xa0_a4_a8),
    ("steel_galvanized", "镀锌角钢", 0xbc_c8_d0),
    ("punch_offcut", "冲孔角料", 0x60_64_68),
    ("circuit_breaker", "断路器", 0x50_60_70),
    ("instrument_xfmr", "互感器", 0x8c_60_40),
    ("protect_relay", "电磁保护继电器", 0xa0_8c_50),
    ("switch_cabinet_raw", "待试开关柜", 0x68_74_80),
    ("switch_cabinet", "开关柜", 0x48_68_58),
    ("switch_cabinet_miswired", "接错线的开关柜", 0x80_58_48),
    ("tower_kit_straight", "直线塔件", 0x90_9c_a8),
    ("tower_kit_corner", "转角塔件", 0x80_8c_98),
    ("tower_kit_terminal", "终端塔件", 0x70_7c_88),
];

/// 装配机里的做法：塔件拼装、接错的柜子返工、角料回炉。
const USES: [Use; 5] = [
    (
        "tower_straight",
        ("tower_kit_straight", 1),
        &[
            ("steel_galvanized", 16),
            ("forging_steel", 2),
            ("insulator_hv", 3),
        ],
    ),
    (
        "tower_corner",
        ("tower_kit_corner", 1),
        &[
            ("steel_galvanized", 24),
            ("forging_steel", 4),
            ("insulator_hv", 6),
        ],
    ),
    (
        "tower_terminal",
        ("tower_kit_terminal", 1),
        &[
            ("steel_galvanized", 32),
            ("forging_steel", 4),
            ("insulator_hv", 6),
            ("bushing_hv", 3),
        ],
    ),
    (
        "cabinet_rewire",
        ("switch_cabinet", 1),
        &[("switch_cabinet_miswired", 1), ("wire_copper", 4)],
    ),
    ("offcut_remelt", ("plate_steel", 1), &[("punch_offcut", 4)]),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
