//! 铁路货运（#5269）：轨道、车站、装卸设备、变电所，和机车、货车的装配配方（数量暂定）。
//!
//! 运行规则在 `mw-railway`。蒸汽机车和敞车只用蒸汽时代的料，电力机车和接触网要电缆与电路板。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 12] = [
    (
        "rail_track",
        "标准轨",
        &[("iron_plate", 1), ("plank", 1), ("gravel", 1)],
    ),
    (
        "rail_signal",
        "闭塞信号机",
        &[("iron_plate", 4), ("pipe", 2)],
    ),
    (
        "rail_siding",
        "会让轨",
        &[("iron_plate", 3), ("plank", 2), ("gravel", 2)],
    ),
    (
        "rail_catenary",
        "接触网轨",
        &[("iron_plate", 2), ("cable_t1", 2), ("copper_plate", 2)],
    ),
    (
        "rail_station",
        "货运车站",
        &[("plank", 16), ("iron_plate", 16), ("plate_brass", 8)],
    ),
    (
        "rail_chute",
        "矿石漏斗仓",
        &[("iron_plate", 16), ("plank", 8), ("gear_brass", 2)],
    ),
    (
        "rail_tippler",
        "翻车机",
        &[("iron_plate", 32), ("gear_brass", 8), ("plate_brass", 8)],
    ),
    (
        "rail_arm",
        "装卸鹤管",
        &[("pipe", 8), ("iron_plate", 8), ("gear_brass", 2)],
    ),
    (
        "rail_cold_dock",
        "冷藏月台",
        &[
            ("iron_plate", 16),
            ("pipe", 8),
            ("cable_t1", 4),
            ("circuit", 2),
        ],
    ),
    (
        "rail_box_crane",
        "集装箱吊",
        &[("plate_steel", 32), ("gear_brass", 8), ("circuit", 4)],
    ),
    (
        "rail_gantry",
        "长大件龙门吊",
        &[("plate_steel", 24), ("gear_brass", 12), ("iron_plate", 16)],
    ),
    (
        "rail_substation",
        "牵引变电所",
        &[
            ("plate_steel", 8),
            ("cable_t1", 16),
            ("copper_plate", 16),
            ("circuit", 4),
        ],
    ),
];

/// 机车和货车：只有物品，放进车站进货格就编进列车。
const GOODS: [Good; 8] = [
    ("rail_loco_steam", "蒸汽机车", 0x3a3a3e),
    ("rail_loco_diesel", "内燃机车", 0xc8682c),
    ("rail_loco_electric", "电力机车", 0x2f6fae),
    ("rail_wagon_bulk", "敞车", 0x6e5340),
    ("rail_wagon_tank", "罐车", 0x8a9096),
    ("rail_wagon_cold", "冷藏车", 0xdfe8ec),
    ("rail_wagon_container", "集装箱平车", 0x3f7d55),
    ("rail_wagon_long", "长大货物车", 0xa08a3c),
];

/// 车辆的装配，成批铺轨，灰渣做道砟，旧轨回炉。
const USES: [Use; 11] = [
    (
        "rail_loco_steam",
        ("rail_loco_steam", 1),
        &[
            ("plate_brass", 32),
            ("firebrick", 16),
            ("pipe", 16),
            ("gear_brass", 8),
            ("iron_plate", 32),
        ],
    ),
    (
        "rail_loco_diesel",
        ("rail_loco_diesel", 1),
        &[
            ("plate_steel", 48),
            ("pipe", 16),
            ("gear_steel", 8),
            ("circuit", 4),
        ],
    ),
    (
        "rail_loco_electric",
        ("rail_loco_electric", 1),
        &[
            ("plate_steel", 48),
            ("cable_t1", 32),
            ("copper_plate", 32),
            ("circuit", 16),
        ],
    ),
    (
        "rail_wagon_bulk",
        ("rail_wagon_bulk", 1),
        &[("iron_plate", 16), ("plank", 8), ("gear_brass", 2)],
    ),
    (
        "rail_wagon_tank",
        ("rail_wagon_tank", 1),
        &[("plate_brass", 16), ("pipe", 4), ("iron_plate", 8)],
    ),
    (
        "rail_wagon_cold",
        ("rail_wagon_cold", 1),
        &[("plate_steel", 12), ("plank", 16), ("pipe", 8)],
    ),
    (
        "rail_wagon_container",
        ("rail_wagon_container", 1),
        &[("plate_steel", 16), ("gear_brass", 2)],
    ),
    (
        "rail_wagon_long",
        ("rail_wagon_long", 1),
        &[("plate_steel", 24), ("gear_brass", 4)],
    ),
    (
        "rail_track_steel",
        ("rail_track", 8),
        &[("rod_steel", 8), ("plank", 8), ("gravel", 8)],
    ),
    (
        "rail_ballast_ash",
        ("gravel", 4),
        &[("ash", 4), ("stone", 1)],
    ),
    ("rail_track_scrap", ("iron_plate", 6), &[("rail_track", 8)]),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
