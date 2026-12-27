//! 轨道升降机的地面部件：缆绳锚点、缆段、爬升器和货舱（数量全部暂定）。规则归 `mw-tether`。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 1] = [("tether_anchor_t6", "缆绳锚点", &parts_t6(128, 48, 8))];

/// 装配出来、只有物品的成品。
const GOODS: [Good; 9] = [
    ("tether_segment", "缆段", 0x48_50_68),
    ("tether_climber", "货运爬升器", 0xc8_a0_40),
    ("tether_station", "缆上会车站", 0x90_a0_b0),
    ("tether_core", "缆用导电芯", 0xc0_70_40),
    ("tether_pod_crystal", "缆运长晶舱", 0x80_70_c0),
    ("tether_pod_fiber", "缆运拉丝舱", 0x50_a0_b0),
    ("tether_pod_alloy", "缆运熔滴舱", 0xb0_80_60),
    ("tether_pod_power", "缆运电池舱", 0x60_a0_70),
    ("tether_pod_water", "缆运水舱", 0x60_90_c0),
];

/// 长丝浸胶并成一段缆；货舱比补给火箭省一枚探空火箭。
const USES: [Use; 9] = [
    (
        "tether_segment",
        ("tether_segment", 1),
        &[("nanotube_filament", 2), ("epoxy_resin", 1)],
    ),
    (
        "tether_climber",
        ("tether_climber", 1),
        &[
            ("actuator_t6", 4),
            ("casing_t6", 2),
            ("control_board_t6", 1),
        ],
    ),
    (
        "tether_station",
        ("tether_station", 1),
        &[
            ("casing_t6", 4),
            ("actuator_t6", 2),
            ("control_board_t6", 1),
        ],
    ),
    (
        "tether_core",
        ("tether_core", 1),
        &[
            ("cable_t6", 40),
            ("nanotube_filament", 16),
            ("epoxy_resin", 8),
        ],
    ),
    (
        "tether_pod_crystal",
        ("tether_pod_crystal", 1),
        &[("orb_crucible", 1), ("plate_aluminum", 2)],
    ),
    (
        "tether_pod_fiber",
        ("tether_pod_fiber", 1),
        &[("orb_spool", 1), ("plate_aluminum", 2)],
    ),
    (
        "tether_pod_alloy",
        ("tether_pod_alloy", 1),
        &[("orb_ampoule", 1), ("plate_aluminum", 2)],
    ),
    (
        "tether_pod_power",
        ("tether_pod_power", 1),
        &[("orb_battery", 1), ("plate_aluminum", 2)],
    ),
    (
        "tether_pod_water",
        ("tether_pod_water", 1),
        &[("orb_ice", 1), ("plate_aluminum", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
