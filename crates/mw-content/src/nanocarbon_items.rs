//! 纳米碳厂的设备、中间料和用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 石墨烯、短纳米管和长纳米管各有自己的气相沉积炉和酸洗槽：产物由催化剂和炉型决定。
//! 长丝是超越时代缆绳的前置。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 9] = [
    ("plant_terminal_nano", "纳米碳厂终端", &parts_t6(16, 4, 4)),
    ("nano_cvd_short_t6", "短管流化沉积炉", &parts_t6(48, 8, 4)),
    ("nano_cvd_long_t6", "长管阵列沉积炉", &parts_t6(64, 8, 6)),
    ("nano_cvd_graphene_t6", "石墨烯沉积炉", &parts_t6(56, 8, 4)),
    ("nano_wash_short_t6", "短管酸洗槽", &parts_t6(32, 8, 2)),
    ("nano_wash_long_t6", "长管酸洗槽", &parts_t6(32, 8, 2)),
    ("nano_etch_t6", "铜箔蚀刻槽", &parts_t6(32, 8, 2)),
    ("nano_disperser_t6", "导电填料分散机", &parts_t6(24, 12, 2)),
    ("nano_spinner_t6", "纳米管纺丝机", &parts_t6(32, 24, 6)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 10] = [
    ("nano_catalyst_ni", "镍催化剂床", 0x9a_a8_8c),
    ("nano_catalyst_fe", "铁催化剂床", 0xa8_90_80),
    ("cnt_short_soot", "带渣短纳米管", 0x40_40_3c),
    ("cnt_forest", "带渣纳米管阵列", 0x34_30_30),
    ("graphene_foil", "铜箔石墨烯", 0x8a_60_48),
    ("nanotube_short", "短纳米管", 0x22_24_28),
    ("nanotube_long", "长纳米管", 0x18_1a_22),
    ("graphene_sheet", "石墨烯片", 0x50_58_64),
    ("conductive_filler", "导电填料", 0x2c_30_38),
    ("nanotube_filament", "纳米管长丝", 0x60_68_80),
];

/// 装配机里的做法：两种催化剂；石墨烯和填料顶替一部分老料。
const USES: [Use; 5] = [
    (
        "nano_catalyst_ni",
        ("nano_catalyst_ni", 4),
        &[("alumina", 2), ("powder_nickel", 2)],
    ),
    (
        "nano_catalyst_fe",
        ("nano_catalyst_fe", 4),
        &[("alumina", 2), ("powder_iron", 2)],
    ),
    // 石墨烯导热快，裂变堆的散热片不用整块金属。
    (
        "heat_sink_graphene",
        ("fission_heat_sink", 2),
        &[("graphene_sheet", 4), ("copper_plate", 2)],
    ),
    // 石墨烯电极省掉配浆、涂布和辊压。
    (
        "cell_graphene",
        ("battery_cell", 4),
        &[
            ("graphene_sheet", 2),
            ("lithium_salt", 1),
            ("separator_film", 2),
            ("plate_steel", 1),
        ],
    ),
    // 掺了短管的护套不再要电路板。
    (
        "cable_filled",
        ("cable_t6", 2),
        &[
            ("conductive_filler", 4),
            ("cable_t5", 3),
            ("sheet_polyethylene", 2),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
