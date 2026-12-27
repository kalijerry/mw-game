//! 蒸汽时代的木材深加工（数量暂定）：干馏、烘干、胶合和防腐的设备、中间料与去处。工序在 `data/timber_chem.json`。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 5] = [
    (
        "wood_retort",
        "木材干馏窑",
        &[("firebrick", 16), ("iron_plate", 8), ("pipe", 4)],
    ),
    (
        "lumber_kiln",
        "窑干房",
        &[("brick", 16), ("pipe", 4), ("plank", 16)],
    ),
    (
        "veneer_lathe",
        "单板旋切机",
        &[("iron_plate", 12), ("gear_brass", 4)],
    ),
    (
        "hot_press",
        "热压机",
        &[("iron_plate", 16), ("pipe", 4), ("gear_brass", 2)],
    ),
    (
        "pressure_impregnator",
        "压力浸注罐",
        &[("plate_brass", 12), ("iron_plate", 8), ("pipe", 8)],
    ),
];

const GOODS: [Good; 5] = [
    ("dry_lumber", "烘干板材", 0x00c8_a064),
    ("veneer", "单板", 0x00d9_b878),
    ("plywood", "胶合板", 0x00b8_8a50),
    ("fiberboard", "纤维板", 0x009c_7a54),
    ("treated_timber", "防腐木", 0x004a_3826),
];

/// 去处：防腐木当枕木多铺铁轨，胶合板省料做船，纤维板做箱子。
const USES: [Use; 3] = [
    (
        "rail_on_treated_timber",
        ("rail", 32),
        &[("iron_ingot", 6), ("treated_timber", 2)],
    ),
    ("boat_of_plywood", ("boat", 2), &[("plywood", 5)]),
    ("chest_of_fiberboard", ("chest", 3), &[("fiberboard", 8)]),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
