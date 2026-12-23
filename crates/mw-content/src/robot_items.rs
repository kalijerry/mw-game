//! 机器人厂的设备、中间料和成品：方块、物品和配方（数量全部暂定）。工序归厂房那一侧，成品怎么干活归 `mw-crew`。
//!
//! 每台设备是一个工位，自己放、自己拆；控制柜、配电柜和上下料台用各厂共用的那几种。

use crate::whole_machines::{parts, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 13] = [
    ("plant_terminal_robot", "机器人厂终端", &parts(16, 8, 6)),
    ("rb_winder_t6", "电机绕线机", &parts(24, 16, 2)),
    ("rb_reducer_bench_t6", "减速器装配台", &parts(16, 24, 2)),
    ("rb_joint_line_t6", "关节装配线", &parts(32, 16, 4)),
    ("rb_head_bench_t6", "感知头装配台", &parts(12, 4, 6)),
    ("rb_head_hand_t6", "感知头手装台", &parts(8, 4, 2)),
    ("rb_carrier_line_t6", "搬运机总装线", &parts(40, 24, 4)),
    ("rb_builder_line_t6", "施工机总装线", &parts(48, 32, 4)),
    ("rb_carrier_cage_t6", "悬停调试笼", &parts(24, 8, 6)),
    ("rb_builder_course_t6", "行走调试道", &parts(32, 8, 6)),
    ("rb_coil_printer_t7", "线圈印刷机", &parts(40, 16, 8)),
    ("rb_direct_joint_t7", "直驱关节台", &parts(32, 16, 8)),
    // 厂房条件：数据中心用的是同一种地板。
    (
        "plant_esd_floor",
        "防静电地板",
        &[("plate_aluminum", 2), ("powder_carbon", 1)],
    ),
];

/// 厂内流转的料，最后两样是成品：编号、名字、颜色。
const GOODS: [Good; 9] = [
    ("servo_motor", "伺服电机", 0xb8_74_40),
    ("joint_reducer", "关节减速器", 0x9a_a2_aa),
    ("flat_coil", "印刷线圈", 0xd0_80_48),
    ("joint_module", "关节模组", 0xe6_e8_ea),
    ("sensor_head", "感知头", 0x30_60_78),
    ("carrier_untested", "待调试搬运机", 0xd8_dc_e0),
    ("builder_untested", "待调试施工机", 0xd8_b0_40),
    ("robot_carrier", "搬运机器人", 0xf0_f2_f4),
    ("robot_builder", "施工机器人", 0xf0_b8_30),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
