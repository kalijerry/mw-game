//! 化合物半导体、微波与无线（信息时代，数量暂定）：方块、物品和装配配方。机器工序在
//! `data/rf_chem.json`，链路规则在 `mw-radio`。
//!
//! 砷从铜冶炼烟灰里提；含砷液只能进固化槽，不走普通废水线。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 14] = [
    (
        "soot_leacher",
        "烟灰浸出槽",
        &[("plate_steel", 12), ("pipe", 4), ("control_board_t5", 1)],
    ),
    (
        "gaas_puller",
        "单晶炉",
        &[
            ("firebrick", 16),
            ("plate_titanium", 8),
            ("control_board_t5", 2),
        ],
    ),
    (
        "gaas_saw",
        "砷化镓线锯",
        &[
            ("plate_steel", 8),
            ("gear_steel", 4),
            ("control_board_t5", 1),
        ],
    ),
    (
        "epitaxy_reactor",
        "外延炉",
        &[("plate_titanium", 12), ("pipe", 4), ("control_board_t5", 2)],
    ),
    (
        "arsenic_fixer",
        "含砷液固化槽",
        &[("concrete", 8), ("plate_steel", 8), ("pipe", 2)],
    ),
    (
        "rf_bench",
        "射频调试台",
        &[("plate_aluminum", 8), ("control_board_t5", 2)],
    ),
    (
        "antenna_low",
        "低频鞭状天线",
        &[("rf_module", 1), ("wire", 16), ("plate_steel", 4)],
    ),
    (
        "antenna_mid",
        "中频天线",
        &[("rf_module", 2), ("waveguide", 4), ("plate_aluminum", 4)],
    ),
    (
        "antenna_high",
        "高频天线",
        &[
            ("rf_module", 4),
            ("feed_line", 2),
            ("waveguide", 8),
            ("plate_aluminum", 4),
        ],
    ),
    (
        "dish_low",
        "低频大型天线",
        &[
            ("antenna_low", 1),
            ("reflector_panel", 8),
            ("plate_steel", 8),
        ],
    ),
    (
        "dish_mid",
        "中频抛物面天线",
        &[
            ("antenna_mid", 1),
            ("reflector_panel", 8),
            ("plate_steel", 8),
        ],
    ),
    (
        "dish_high",
        "高频抛物面天线",
        &[
            ("antenna_high", 1),
            ("reflector_panel", 12),
            ("plate_steel", 8),
        ],
    ),
    (
        "radio_console",
        "无线控制台",
        &[("rf_module", 4), ("control_board_t5", 2), ("glass", 4)],
    ),
    (
        "radio_terminal",
        "远端终端",
        &[
            ("rf_module", 2),
            ("control_board_t5", 1),
            ("plate_steel", 4),
        ],
    ),
];

/// 工序里流转的中间料。
const GOODS: [Good; 11] = [
    ("arsenic_oxide", "三氧化二砷", 0xD8_D8_C0),
    ("arsenic_cake", "固化砷渣", 0x70_78_68),
    ("gaas_ingot", "砷化镓单晶", 0x50_58_68),
    ("gaas_offcut", "砷化镓边角料", 0x68_70_80),
    ("gaas_wafer", "砷化镓晶片", 0x88_90_A8),
    ("gaas_epi", "砷化镓外延片", 0x98_78_B0),
    ("rf_die", "射频管芯", 0x38_38_50),
    ("rf_module", "射频模块", 0x3C_70_48),
    ("waveguide", "波导管", 0xC8_A0_50),
    ("feed_line", "调谐馈线", 0xB0_78_38),
    ("reflector_panel", "反射面板", 0xC0_C8_D0),
];

/// 装配机里的几步。
const USES: [Use; 3] = [
    ("waveguide", ("waveguide", 4), &[("plate_brass", 4)]),
    (
        "feed_line",
        ("feed_line", 2),
        &[("waveguide", 2), ("wire", 4)],
    ),
    (
        "reflector_panel",
        ("reflector_panel", 4),
        &[("plate_aluminum", 4), ("wire", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
