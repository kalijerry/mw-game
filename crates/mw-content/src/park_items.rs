//! 园区管廊：管子、进出口站、气柜、背压机和热水、压缩空气的设备（数量全部暂定）。
//!
//! 管廊怎么分流、损失多少归 `mw-utility-net`，接线归 `mw-mod-utility`，工序在 `data/topics/park.json`，
//! 背压机的发电数值在 `data/power_shard.json`。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。前四样是管子，一件一格。
const MACHINES: [Entry; 11] = [
    ("park_pipe", "管廊支管", &[("plate_steel", 1), ("pipe", 1)]),
    (
        "park_pipe_lagged",
        "保温支管",
        &[("plate_steel", 1), ("pipe", 1), ("brick", 1)],
    ),
    ("park_main", "管廊干管", &[("plate_steel", 3), ("pipe", 2)]),
    (
        "park_main_lagged",
        "保温干管",
        &[("plate_steel", 3), ("pipe", 2), ("brick", 3)],
    ),
    ("park_inlet", "管廊进口站", &station(8, 2)),
    ("park_outlet", "管廊出口站", &station(8, 2)),
    ("gas_holder", "气柜", &station(48, 8)),
    ("back_pressure_turbine", "背压汽轮机", &station(32, 16)),
    ("heat_station", "换热站", &station(16, 4)),
    ("air_compressor_station", "集中空压站", &station(24, 12)),
    ("heated_digester", "加温沼气池", &station(16, 4)),
];

const fn station(plates: u32, gears: u32) -> [(&'static str, u32); 3] {
    [("plate_steel", plates), ("gear_steel", gears), ("pipe", 8)]
}

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
