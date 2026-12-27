//! 大件运输（#5370）：重载路面、钢桥面、航标、发运场、就位座、胎架、吊机，和车船吊具的装配配方（数量暂定）。
//!
//! 运行规则在 `mw-heavyhaul`。公路车和小吊机用铁板黄铜就能造，重型车和大吊机要钢。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 8] = [
    (
        "haul_road",
        "重载路面",
        &[("gravel", 2), ("stone", 2), ("iron_plate", 1)],
    ),
    (
        "haul_deck",
        "钢桥面",
        &[("plate_steel", 2), ("iron_plate", 2)],
    ),
    ("haul_buoy", "航道浮标", &[("iron_plate", 2), ("plank", 2)]),
    (
        "haul_yard",
        "超限件发运场",
        &[("iron_plate", 32), ("gear_brass", 8), ("plate_brass", 16)],
    ),
    (
        "haul_pad",
        "大件就位座",
        &[("iron_plate", 32), ("plate_steel", 8), ("stone", 16)],
    ),
    (
        "haul_jig",
        "预拼胎架",
        &[("plate_steel", 4), ("iron_plate", 4)],
    ),
    (
        "haul_crane",
        "桅杆吊",
        &[("iron_plate", 24), ("pipe", 8), ("gear_brass", 8)],
    ),
    (
        "haul_crane_heavy",
        "重型吊机",
        &[("plate_steel", 48), ("gear_steel", 16), ("circuit", 8)],
    ),
];

/// 车、船和吊具：只有物品，放进发运场进货格使用。
const GOODS: [Good; 4] = [
    ("haul_flatbed", "公路平板车", 0x8a6a3a),
    ("haul_flatbed_heavy", "重型液压平板车", 0xb04a32),
    ("haul_barge", "甲板驳船", 0x35607a),
    ("haul_cradle", "支座吊具", 0x9a9a9e),
];

/// 车船的装配和成批铺路。
const USES: [Use; 7] = [
    (
        "haul_flatbed",
        ("haul_flatbed", 1),
        &[("iron_plate", 24), ("gear_brass", 4), ("plank", 16)],
    ),
    (
        "haul_flatbed_heavy",
        ("haul_flatbed_heavy", 1),
        &[("plate_steel", 32), ("gear_steel", 8), ("pipe", 16)],
    ),
    (
        "haul_barge",
        ("haul_barge", 1),
        &[("plank", 64), ("iron_plate", 24)],
    ),
    (
        "haul_cradle",
        ("haul_cradle", 2),
        &[("plate_steel", 2), ("iron_plate", 4)],
    ),
    (
        "haul_road_batch",
        ("haul_road", 16),
        &[("gravel", 24), ("stone", 24), ("iron_plate", 12)],
    ),
    (
        "haul_road_ash",
        ("haul_road", 4),
        &[("ash", 8), ("stone", 4), ("iron_plate", 2)],
    ),
    ("haul_road_scrap", ("gravel", 8), &[("haul_road", 8)]),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
