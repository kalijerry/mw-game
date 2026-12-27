//! 面板厂的设备、中间料和两种显示屏，以及屏幕送到别处的用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是一个工位，自己放、自己拆；要多出屏幕就多摆几台。监控屏和指挥台由玩法包登记，
//! 用屏幕做它们的配方也写在那一边。

use crate::whole_machines::{parts, parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。末尾那台归汽车厂用，装的是这里出的屏幕。
const MACHINES: [Entry; 11] = [
    ("plant_terminal_display", "面板厂终端", &parts(16, 4, 4)),
    ("dp_coater_t5", "面板镀膜线", &parts(64, 12, 4)),
    ("dp_stepper_t5", "面板光刻机", &parts(56, 16, 8)),
    ("dp_etcher_t5", "湿法刻蚀线", &parts(48, 12, 2)),
    ("dp_cell_line_t5", "成盒线", &parts(48, 24, 4)),
    ("dp_bonder_t5", "模组贴合机", &parts(24, 12, 3)),
    ("dp_tester_t5", "点亮检测台", &parts(16, 4, 4)),
    ("dp_evaporator_t6", "发光层蒸镀机", &parts_t6(80, 16, 8)),
    ("dp_sealer_t6", "薄膜封装线", &parts_t6(48, 16, 6)),
    ("dp_bonder_t6", "薄屏贴合机", &parts_t6(32, 16, 6)),
    ("car_dash_line_t5", "数字仪表装配台", &parts(16, 8, 2)),
];

/// 厂内流转的料和成品：编号、名字、颜色。
const GOODS: [Good; 9] = [
    ("panel_filmed", "镀膜玻璃", 0x7a_6c_a8),
    ("panel_exposed", "曝光玻璃", 0x9a_7a_b8),
    ("panel_array", "阵列玻璃", 0x5a_7c_9c),
    ("panel_cell", "液晶盒", 0x3a_50_60),
    ("panel_module", "待检屏", 0x3c_42_4c),
    ("panel_lit", "发光玻璃", 0xa8_50_6c),
    ("panel_thin", "薄屏片", 0x70_38_58),
    ("display_panel", "液晶显示屏", 0x38_78_a8),
    ("display_panel_fine", "自发光显示屏", 0x20_a0_b0),
];

/// 屏幕的用法。不用屏幕的老配方照样能做，这里一块屏出得更多。
const USES: [Use; 3] = [
    (
        "screen_info",
        ("info_screen", 4),
        &[("display_panel", 1), ("plate_aluminum", 1)],
    ),
    (
        "screen_console",
        ("control_console", 1),
        &[
            ("display_panel", 2),
            ("control_board_t3", 1),
            ("plate_steel", 2),
        ],
    ),
    (
        "screen_handheld",
        ("handheld_info_screen", 1),
        &[("display_panel_fine", 1), ("plate_plastic", 1)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
