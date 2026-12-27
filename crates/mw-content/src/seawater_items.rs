//! 海水和苦卤（数量暂定）：取水、盐田、淡化、苦卤提取的设备、中间料与去处。工序在 `shard_items/seawater_recipes.rs`。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 10] = [
    (
        "sea_intake",
        "海水取水口",
        &[("iron_plate", 8), ("pipe", 8), ("gear_brass", 2)],
    ),
    (
        "sea_outfall",
        "海水排水口",
        &[("iron_plate", 4), ("pipe", 6)],
    ),
    ("salt_pan", "蒸发池", &[("brick", 16), ("sand", 8)]),
    ("crystal_pan", "结晶池", &[("brick", 16), ("plank", 8)]),
    (
        "sea_evaporator",
        "蒸汽蒸发器",
        &[("iron_plate", 16), ("pipe", 8), ("plate_brass", 4)],
    ),
    (
        "sea_distiller",
        "海水蒸馏塔",
        &[("plate_stainless", 8), ("pipe", 12), ("circuit", 4)],
    ),
    (
        "ro_unit",
        "反渗透装置",
        &[("plate_stainless", 8), ("pipe", 8), ("circuit", 6)],
    ),
    (
        "brine_reactor",
        "卤水反应槽",
        &[("iron_plate", 12), ("pipe", 4), ("gear_brass", 2)],
    ),
    (
        "bromine_stripper",
        "吹溴塔",
        &[("plate_stainless", 6), ("pipe", 8), ("brick", 8)],
    ),
    (
        "lithium_column",
        "锂吸附柱",
        &[("plate_stainless", 8), ("pipe", 8), ("circuit", 4)],
    ),
];

const GOODS: [Good; 7] = [
    ("ro_cartridge", "反渗透滤芯", 0x00e8_e4d8),
    ("magnesium_hydroxide", "氢氧化镁", 0x00e4_e8e8),
    ("li_sorbent", "锂吸附剂", 0x0070_9ab0),
    ("li_sorbent_loaded", "载锂吸附剂", 0x0090_b4c8),
    ("li_sorbent_fouled", "载锂带镁吸附剂", 0x00a8_a890),
    ("li_sorbent_spent", "待再生吸附剂", 0x006a_6458),
    ("bromine_retardant", "溴系阻燃剂", 0x00d0_8a48),
];

/// 去处：滤芯和吸附剂自己做，石膏进水泥，阻燃剂做覆铜板。
const USES: [Use; 4] = [
    (
        "ro_cartridge",
        ("ro_cartridge", 4),
        &[("tube_polypropylene", 1), ("glass_fiber", 4)],
    ),
    (
        "li_sorbent",
        ("li_sorbent", 4),
        &[("alumina", 4), ("lithium_salt", 1)],
    ),
    (
        "cement_with_gypsum",
        ("cement", 6),
        &[("clinker", 4), ("gypsum", 1)],
    ),
    (
        "laminate_retardant",
        ("pcb_laminate", 8),
        &[
            ("glass_fiber_sheet", 1),
            ("copper_plate", 1),
            ("bromine_retardant", 1),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
