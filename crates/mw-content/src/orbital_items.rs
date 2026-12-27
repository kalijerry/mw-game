//! 轨道采矿的中间料、采矿火箭和它们的装配配方（数量全部暂定）。发射归 `mw-launch`。
//!
//! 勘测火箭带回矿团坐标图，一张图造一枚采矿火箭；矿和无人机分批落回发射台。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 轨道采矿不加设备：装配机造零件，发射场收发。
const MACHINES: [Entry; 0] = [];

const GOODS: [Good; 16] = [
    ("clump_chart_a", "金属质矿团坐标图", 0x9a_8a_78),
    ("clump_chart_b", "硅质矿团坐标图", 0xa8_b4_c0),
    ("clump_chart_c", "碳质矿团坐标图", 0x50_50_5a),
    ("clump_chart_d", "冰质矿团坐标图", 0xb8_e0_f0),
    ("survey_probe", "勘测探头", 0x70_b0_c0),
    ("drill_bit_heavy", "重型钻头", 0x8a_6a_40),
    ("vehicle_drone_used", "待检修的无人机", 0x6a_70_70),
    ("rocket_survey", "勘测火箭", 0xd8_90_40),
    ("rocket_miner_a", "金属质采矿火箭", 0x68_78_a0),
    ("rocket_miner_b", "硅质采矿火箭", 0x68_78_a0),
    ("rocket_miner_c", "碳质采矿火箭", 0x68_78_a0),
    ("rocket_miner_d", "冰质采矿火箭", 0x68_78_a0),
    ("rocket_miner_a_heavy", "金属质重钻采矿火箭", 0x68_78_a0),
    ("rocket_miner_b_heavy", "硅质重钻采矿火箭", 0x68_78_a0),
    ("rocket_miner_c_heavy", "碳质重钻采矿火箭", 0x68_78_a0),
    ("rocket_miner_d_heavy", "冰质重钻采矿火箭", 0x68_78_a0),
];

const USES: [Use; 18] = [
    (
        "survey_probe",
        ("survey_probe", 1),
        &[("pv_cell_fine", 8), ("ic_g3", 2)],
    ),
    (
        "rocket_survey",
        ("rocket_survey", 1),
        &[("rocket_sounding", 1), ("survey_probe", 1)],
    ),
    (
        "drill_bit",
        ("drill_bit", 1),
        &[("ingot_tungsten", 4), ("plate_titanium", 2)],
    ),
    (
        "drill_bit_heavy",
        ("drill_bit_heavy", 1),
        &[("drill_bit", 1), ("mat_thruster_alloy", 2)],
    ),
    (
        "vehicle_drone",
        ("vehicle_drone", 2),
        &[("battery_pack_t2", 1), ("ic_g3", 1), ("plate_aluminum", 4)],
    ),
    (
        "vehicle_drone_refit",
        ("vehicle_drone", 4),
        &[("vehicle_drone_used", 4), ("ic_g3", 1)],
    ),
    (
        "station_shuttle",
        ("station_shuttle", 1),
        &[("plate_titanium", 8), ("plate_aluminum", 16)],
    ),
    (
        "station_fuel",
        ("station_fuel", 1),
        &[("propellant_can", 2)],
    ),
    (
        "station_fuel_ice",
        ("station_fuel", 4),
        &[("mat_clump_d", 1)],
    ),
    (
        "vehicle_shuttle",
        ("vehicle_shuttle", 1),
        &[("station_shuttle", 1), ("station_fuel", 2)],
    ),
    (
        "rocket_miner_a",
        ("rocket_miner_a", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_a", 1),
            ("drill_bit", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_b",
        ("rocket_miner_b", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_b", 1),
            ("drill_bit", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_c",
        ("rocket_miner_c", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_c", 1),
            ("drill_bit", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_d",
        ("rocket_miner_d", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_d", 1),
            ("drill_bit", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_a_heavy",
        ("rocket_miner_a_heavy", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_a", 1),
            ("drill_bit_heavy", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_b_heavy",
        ("rocket_miner_b_heavy", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_b", 1),
            ("drill_bit_heavy", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_c_heavy",
        ("rocket_miner_c_heavy", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_c", 1),
            ("drill_bit_heavy", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
    (
        "rocket_miner_d_heavy",
        ("rocket_miner_d_heavy", 1),
        &[
            ("rocket_carrier", 1),
            ("clump_chart_d", 1),
            ("drill_bit_heavy", 1),
            ("vehicle_drone", 4),
            ("vehicle_shuttle", 2),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
