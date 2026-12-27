//! 冷却水与制冷：冷管、冷却塔、制冷机组和用冷设备（数量全部暂定）。
//!
//! 冷量怎么分归 `mw-cold` 和 `mw-mod-cold`，工序在 `data/cold_chem.json`。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。前六样是管子，一件一格。
const MACHINES: [Entry; 19] = [
    (
        "cooling_water_pipe",
        "冷却水管",
        &[("iron_plate", 1), ("linkage", 1)],
    ),
    (
        "cooling_water_main",
        "冷却水总管",
        &[("iron_plate", 3), ("linkage", 1)],
    ),
    ("cold_pipe", "冷管", &[("plate_steel", 1), ("linkage", 1)]),
    (
        "cold_pipe_lagged",
        "保温冷管",
        &[("plate_steel", 1), ("plate_rubber", 1)],
    ),
    ("cold_main", "冷总管", &[("plate_steel", 3), ("linkage", 1)]),
    (
        "cold_main_lagged",
        "保温冷总管",
        &[("plate_steel", 3), ("plate_rubber", 3)],
    ),
    ("cooling_tower_wet_t4", "凉水塔", &station(16, 4, 1)),
    ("air_cooler_bank_t4", "空冷器组", &station(24, 12, 1)),
    ("river_intake_t4", "江水直流取水口", &station(8, 8, 1)),
    ("chiller_water_t4", "氨压缩冷水机组", &chiller(16, 8)),
    ("chiller_brine_t4", "氨压缩盐水机组", &chiller(24, 12)),
    ("jacket_reactor_t4", "夹套反应釜", &station(24, 4, 2)),
    ("cold_exchanger_t4", "深度冷却器", &station(20, 4, 1)),
    ("quench_tank_t4", "急冷槽", &station(16, 2, 1)),
    ("brine_freezer_t4", "盐水冷冻机", &station(20, 8, 2)),
    (
        "cryo_pipe",
        "低温管",
        &[("plate_titanium", 1), ("plate_rubber", 1)],
    ),
    (
        "cryo_pipe_vacuum",
        "真空绝热低温管",
        &[("plate_titanium", 3), ("linkage", 1)],
    ),
    ("helium_refrigerator_t6", "氦制冷机", &parts_t6(24, 12, 4)),
    (
        "sc_magnet",
        "超导磁体",
        &[
            ("hts_tape_high", 16),
            ("plate_titanium", 8),
            ("control_board_t6", 2),
        ],
    ),
];

const fn station(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_steel", plates),
        ("gear_steel", gears),
        ("control_board_t4", boards),
    ]
}

/// 制冷机组出厂时充好冷媒，运行中不用补。
const fn chiller(plates: u32, gears: u32) -> [(&'static str, u32); 4] {
    [
        ("plate_aluminum", plates),
        ("gear_steel", gears),
        ("control_board_t4", 2),
        ("refrigerant_cylinder", 2),
    ]
}

/// 冷媒瓶和急冷出来的硬铁锭：编号、名字、颜色。
const GOODS: [Good; 2] = [
    ("refrigerant_cylinder", "冷媒瓶", 0x6f_a8_b8),
    ("hard_iron_ingot", "急冷硬铁锭", 0x8a_93_a0),
];

/// 硬铁锭做齿轮：四锭出三个，压板机冲压是两锭一个。
const USES: [Use; 1] = [("quenched_gear", ("gear", 3), &[("hard_iron_ingot", 4)])];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
