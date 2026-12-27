//! 重核热线的方块（数量全部暂定）。规则在 `mw-decay`，站点在 `mw-mod-decay`。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use crate::whole_machines::{parts, parts_t6, parts_t7, Entry, Topic};
use serde_json::{json, Value};

/// 编号、名字和配料。
const MACHINES: [Entry; 7] = [
    ("heavy_target_station", "重核靶站", &parts_t7(24, 8, 4)),
    ("nuclide_splitter", "快速分离室", &parts_t7(16, 4, 4)),
    ("nuclide_latch", "冷冻锁存柜", &parts_t6(16, 4, 4)),
    ("nuclide_fixer", "稳定化装置", &parts_t7(24, 8, 6)),
    ("transfer_tube", "核素转移管", &parts(2, 0, 0)),
    (
        "transfer_tube_t7",
        "高速核素转移管",
        &[("plate_platinum", 1), ("drive_t6", 1)],
    ),
    ("target_cooler", "靶冷却块", &parts_t6(8, 0, 1)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};

/// 用超重屏蔽板压重的致密锚桩，省下致密简并料。压机的物品登记得比整件设备晚，所以单独给。
pub(crate) fn anchor_recipe() -> Value {
    let ms = assembled_cost(6).time_ms;
    json!({
        "id": format!("{PROVISIONAL_PREFIX}endgame_superheavy_anchor"),
        "station": "assembler",
        "output": {"item": "gravity_anchor_t2", "count": 1},
        "inputs": [
            {"item": "gravity_anchor", "count": 1},
            {"item": "superheavy_plate", "count": 4},
            {"item": "superconductor_coil_t5", "count": 1},
        ],
        "time_ms": ms,
        "energy": energy_for_time(ms),
    })
}
