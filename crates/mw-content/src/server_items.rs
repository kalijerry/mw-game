//! 服务器的部件与整机（信息时代，数量暂定）：机器和中间料。工序在 `data/server_chem.json`，
//! 整机装配和老化分级在厂房里（`mw_factory_host` 的数据中心），不合格整机在这里换件或拆解。
//!
//! 三条支路可以同时开工：压多层板，做内存和电源模块，钎焊冷板。三路在主板和整机处汇流。

use crate::whole_machines::{Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 5] = [
    (
        "board_press",
        "多层板压机",
        &[("plate_steel", 16), ("pipe", 4), ("control_board_t5", 1)],
    ),
    (
        "dimm_line",
        "内存条贴装线",
        &[
            ("plate_steel", 8),
            ("gear_steel", 4),
            ("control_board_t5", 2),
        ],
    ),
    (
        "psu_bench",
        "电源模块台",
        &[("plate_steel", 8), ("wire", 16), ("control_board_t5", 1)],
    ),
    (
        "coldplate_furnace",
        "冷板钎焊炉",
        &[
            ("firebrick", 16),
            ("plate_steel", 8),
            ("control_board_t5", 1),
        ],
    ),
    (
        "mainboard_line",
        "主板总装线",
        &[
            ("plate_titanium", 8),
            ("gear_steel", 4),
            ("control_board_t5", 2),
        ],
    ),
];

/// 厂内流转的料：编号、名字、颜色。
const GOODS: [Good; 12] = [
    ("mlb_4", "四层线路板", 0x2f_8f_5a),
    ("mlb_8", "八层线路板", 0x1f_6f_4a),
    ("mlb_12", "十二层线路板", 0x12_52_36),
    ("accel_mainboard", "加速型主板", 0x3a_2a_52),
    ("heatsink_fin", "风冷鳍片", 0xb8_bc_c4),
    ("memory_stick", "内存条", 0x3c_7a_50),
    ("psu_module", "冗余电源模块", 0x8a_8f_96),
    ("cold_plate", "水冷板", 0xc0_7a_48),
    ("server_mainboard", "服务器主板", 0x27_5c_40),
    ("server_bare", "待老化服务器", 0x6a_72_7c),
    ("server_reject", "老化不合格整机", 0x7a_4a_40),
    ("retired_server", "退役整机", 0x55_58_60),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
