//! 旧厂换代：换代工位、它们要挨着的配套组件、三种改造包，以及旧工位拆料。
//!
//! 换代工位一批做旧工位若干批的量，工序在厂房那一侧。旧工位拆下来能接着在别处用，也能拆成钢板。

use crate::whole_machines::{parts, Entry, Good, Topic, Use};

/// 换代工位的配料：一个对应方向的改造包加通用结构件。
const fn station(kit: &'static str) -> [(&'static str, u32); 4] {
    [
        (kit, 1),
        ("plate_steel", 32),
        ("motor_unit", 4),
        ("control_board_t4", 4),
    ]
}

const MACHINES: [Entry; 28] = [
    (
        "retrofit_converter_fast",
        "提速转炉",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_converter_saver",
        "节电转炉",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_converter_lean",
        "省料转炉",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_cell_fast",
        "提速电解槽",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_cell_saver",
        "节电电解槽",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_cell_lean",
        "省料电解槽",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_reduction_fast",
        "提速还原电解槽",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_reduction_saver",
        "节电还原电解槽",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_reduction_lean",
        "省料还原电解槽",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_kiln_fast",
        "提速回转窑",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_kiln_saver",
        "节电回转窑",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_kiln_lean",
        "省料回转窑",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_melter_fast",
        "提速熔窑",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_melter_saver",
        "节电熔窑",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_melter_lean",
        "省料熔窑",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_cracker_fast",
        "提速裂化装置",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_cracker_saver",
        "节电裂化装置",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_cracker_lean",
        "省料裂化装置",
        &station("retrofit_kit_lean"),
    ),
    (
        "retrofit_etcher_fast",
        "提速蚀刻线",
        &station("retrofit_kit_fast"),
    ),
    (
        "retrofit_etcher_saver",
        "节电蚀刻线",
        &station("retrofit_kit_saver"),
    ),
    (
        "retrofit_etcher_lean",
        "省料蚀刻线",
        &station("retrofit_kit_lean"),
    ),
    ("retrofit_heat_steel", "余热连铸机", &parts(32, 6, 2)),
    ("retrofit_heat_copper", "余热铜杆铸机", &parts(32, 6, 2)),
    ("retrofit_heat_alum", "余热铝铸机", &parts(32, 6, 2)),
    ("retrofit_heat_cement", "余热篦冷机", &parts(32, 6, 2)),
    ("retrofit_air_station", "集中空压机", &parts(24, 8, 2)),
    ("retrofit_vfd_cabinet", "变频控制柜", &parts(16, 6, 3)),
    ("retrofit_feeder", "计量回收给料器", &parts(20, 8, 2)),
];

const GOODS: [Good; 3] = [
    ("retrofit_kit_fast", "提速改造包", 0xc8_50_38),
    ("retrofit_kit_saver", "节电改造包", 0x3c_98_58),
    ("retrofit_kit_lean", "省料改造包", 0x38_70_b0),
];

const USES: [Use; 10] = [
    (
        "kit_fast",
        ("retrofit_kit_fast", 1),
        &[
            ("servo_motor", 2),
            ("motor_unit", 2),
            ("control_board_t4", 2),
        ],
    ),
    (
        "kit_saver",
        ("retrofit_kit_saver", 1),
        &[
            ("motor_unit_low_loss", 2),
            ("frequency_drive", 1),
            ("control_board_t4", 1),
        ],
    ),
    (
        "kit_lean",
        ("retrofit_kit_lean", 1),
        &[
            ("sensor_head", 2),
            ("plate_titanium", 2),
            ("control_board_t4", 2),
        ],
    ),
    (
        "scrap_steel_converter_t3",
        ("plate_steel", 8),
        &[("steel_converter_t3", 1)],
    ),
    (
        "scrap_copper_cell_t4",
        ("plate_steel", 8),
        &[("copper_cell_t4", 1)],
    ),
    (
        "scrap_alum_cell_t4",
        ("plate_steel", 8),
        &[("alum_cell_t4", 1)],
    ),
    (
        "scrap_cement_kiln_t3",
        ("plate_steel", 8),
        &[("cement_kiln_t3", 1)],
    ),
    (
        "scrap_glass_melter_t4",
        ("plate_steel", 8),
        &[("glass_melter_t4", 1)],
    ),
    (
        "scrap_refinery_cracker_t4",
        ("plate_steel", 8),
        &[("refinery_cracker_t4", 1)],
    ),
    (
        "scrap_pcb_etcher_t4",
        ("plate_steel", 8),
        &[("pcb_etcher_t4", 1)],
    ),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
