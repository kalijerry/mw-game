//! 变流柜、滤波组、换流站和直流线的工作台配方（数量暂定）。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const BOX: &[&str] = &["PMP", "MWM", "PMP"];

const ROWS: &[Row] = &[
    // 硅柜便宜：硅模块加铁壳。
    (
        "rectifier_si",
        1,
        BOX,
        &[("P", "iron_plate"), ("M", "power_module_si"), ("W", "wire")],
    ),
    (
        "rectifier_sic",
        1,
        &["PMP", " W ", "PMP"],
        &[
            ("P", "iron_plate"),
            ("M", "power_module_sic"),
            ("W", "wire"),
        ],
    ),
    (
        "frequency_drive",
        1,
        &["PCP", "MWM"],
        &[
            ("P", "iron_plate"),
            ("C", "control_board_t3"),
            ("M", "power_module_sic"),
            ("W", "wire"),
        ],
    ),
    (
        "harmonic_filter",
        1,
        &["WAW", "WIW", "WAW"],
        &[("W", "wire"), ("A", "plate_aluminum"), ("I", "iron_plate")],
    ),
    (
        "solar_inverter",
        1,
        &["WCW", "PMP"],
        &[
            ("W", "wire"),
            ("C", "control_board_t3"),
            ("P", "iron_plate"),
            ("M", "power_module_si"),
        ],
    ),
    (
        "central_inverter",
        1,
        &["WAW", "PCP", "WAW"],
        &[
            ("W", "wire"),
            ("A", "plate_aluminum"),
            ("P", "iron_plate"),
            ("C", "inverter_cabinet"),
        ],
    ),
    (
        "air_radiator",
        1,
        &["AAA", "PWP"],
        &[("A", "plate_aluminum"), ("P", "iron_plate"), ("W", "wire")],
    ),
    (
        "water_cooler",
        1,
        &["PTP", "PAP"],
        &[
            ("P", "iron_plate"),
            ("T", "fluid_pipe"),
            ("A", "plate_aluminum"),
        ],
    ),
    (
        "inverter_cabinet",
        1,
        &["MCM", "PPP", "M M"],
        &[
            ("M", "power_module_sic"),
            ("C", "control_board_t4"),
            ("P", "iron_plate"),
        ],
    ),
    (
        "converter_station_t3",
        1,
        &["IRI", "FTF"],
        &[
            ("I", "inverter_cabinet"),
            ("R", "rectifier_sic"),
            ("F", "harmonic_filter"),
            ("T", "transformer_t3"),
        ],
    ),
    (
        "converter_station_t5",
        1,
        &["MTM", "MSM", "MMM"],
        &[
            ("M", "power_module_sic"),
            ("T", "transformer_t5"),
            ("S", "converter_station_t3"),
        ],
    ),
    (
        "dc_line",
        8,
        &["AAA", "WWW", "AAA"],
        &[("A", "plate_aluminum"), ("W", "wire")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn converter_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
