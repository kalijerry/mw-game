//! 靶件活化和热室的设备、中间料和用法（数量暂定）。工序在厂房那一侧，规则在 `mw-isotope`。
//!
//! 三条线：长寿命做热源，中等的做探伤和测量源，短寿命的做示踪剂。原有做法全部保留。

use crate::whole_machines::{parts, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 9] = [
    ("plant_terminal_isotope", "同位素车间终端", &parts(16, 4, 4)),
    ("iso_target_press", "靶件装填机", &parts(16, 8, 2)),
    ("iso_core_channel", "堆照孔道", &parts(64, 8, 4)),
    ("iso_beam_target", "束流打靶台", &parts(32, 16, 8)),
    ("iso_pool", "靶件冷却水池", &parts(48, 4, 2)),
    ("iso_hot_cell", "热室", &parts(48, 8, 4)),
    ("iso_hot_cell_heavy", "重屏蔽热室", &parts(64, 16, 6)),
    ("iso_manipulator", "热室机械手", &parts(16, 24, 4)),
    ("iso_dispenser", "屏蔽分装台", &parts(32, 8, 4)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 9] = [
    ("iso_target", "长寿命靶件", 0x70_60_50),
    ("iso_hot", "辐照后的靶件", 0xc0_60_30),
    ("iso_cooled", "冷却好的靶件", 0x90_70_60),
    ("iso_hot_tracer", "辐照后的示踪靶件", 0x70_d0_80),
    ("iso_raw_heat", "分离出的热源同位素", 0xd0_80_40),
    ("iso_raw_gauge", "分离出的放射钴", 0x70_a0_e0),
    ("iso_heat_source", "同位素热源", 0xe0_90_30),
    ("ndt_source", "密封射线源", 0x80_b0_f0),
    ("tracer_vial", "示踪剂瓶", 0xa0_f0_a0),
];

/// 装配机里的做法：热源顶替乏燃料做衰变芯块，射线源做测料位的感知头，示踪剂查漏省下管件返修。
const USES: [Use; 3] = [
    (
        "pellet_from_source",
        ("decay_pellet", 4),
        &[("iso_heat_source", 1), ("plate_steel", 1)],
    ),
    (
        "level_head",
        ("sensor_head", 2),
        &[("ndt_source", 1), ("control_board_t5", 1)],
    ),
    (
        "leak_checked_pipe",
        ("fluid_pipe_t5", 6),
        &[("tracer_vial", 1), ("plate_titanium", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
