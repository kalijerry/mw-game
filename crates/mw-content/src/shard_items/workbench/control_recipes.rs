//! 机器面件、过滤卡、调度件和同频存储的工作台配方（数量暂定）。
//!
//! 推送件和液泵件从蒸汽时代起，每升一级拿上一级做底座；过滤与信号类随铝；
//! 调度网和同频存储到信息时代，用钛。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

/// 面件升级：上一级加四块本时代的板。
const UP: &[&str] = &[" P ", "PBP", " P "];

macro_rules! up {
    ($base:literal, $plate:literal) => {
        &[("B", $base), ("P", $plate)]
    };
}

const ROWS: &[Row] = &[
    (
        "cover_push_t0",
        2,
        &["BKB", " I "],
        &[
            ("B", "plate_brass"),
            ("K", "part_cover_core_t0"),
            ("I", "iron_ingot"),
        ],
    ),
    (
        "cover_push_t1",
        1,
        UP,
        up!("cover_push_t0", "plate_aluminum"),
    ),
    (
        "cover_push_t2",
        1,
        UP,
        up!("cover_push_t1", "plate_titanium"),
    ),
    (
        "cover_push_t3",
        1,
        UP,
        up!("cover_push_t2", "plate_tungsten"),
    ),
    (
        "cover_pump_t0",
        2,
        &["BKB", " Q "],
        &[
            ("B", "plate_brass"),
            ("K", "part_pump_core_t0"),
            ("Q", "fluid_pipe"),
        ],
    ),
    (
        "cover_pump_t1",
        1,
        UP,
        up!("cover_pump_t0", "plate_aluminum"),
    ),
    (
        "cover_pump_t2",
        1,
        UP,
        up!("cover_pump_t1", "plate_titanium"),
    ),
    (
        "cover_pump_t3",
        1,
        UP,
        up!("cover_pump_t2", "plate_tungsten"),
    ),
    (
        "cover_meter",
        2,
        &["ACA", " K "],
        &[
            ("A", "plate_aluminum"),
            ("C", "circuit"),
            ("K", "part_cover_core_t0"),
        ],
    ),
    (
        "cover_signal",
        2,
        &["ACA", " W "],
        &[("A", "plate_aluminum"), ("C", "circuit"), ("W", "wire")],
    ),
    (
        "cover_switch",
        2,
        &["ACA", " I "],
        &[("A", "plate_aluminum"), ("C", "circuit"), ("I", "iron_rod")],
    ),
    (
        "cover_readout",
        2,
        &["AGA", " C "],
        &[("A", "plate_aluminum"), ("C", "circuit"), ("G", "glass")],
    ),
    (
        "filter_card",
        2,
        &["WMW", "ACA"],
        &[
            ("A", "plate_aluminum"),
            ("C", "circuit"),
            ("W", "wire"),
            ("M", "part_mesh"),
        ],
    ),
    (
        "filter_card_wide",
        1,
        &["FAF"],
        &[("F", "filter_card"), ("A", "plate_aluminum")],
    ),
    (
        "filter_card_snapshot",
        1,
        &["FGF"],
        &[("F", "filter_card"), ("G", "glass")],
    ),
    (
        "route_node",
        1,
        &["THT", "CQC", "TCT"],
        &[
            ("T", "plate_titanium"),
            ("C", "circuit"),
            ("Q", "pipe"),
            ("H", "part_route_chip"),
        ],
    ),
    (
        "route_desk_block",
        1,
        &["TGT", "TCT", "TTT"],
        &[("T", "plate_titanium"), ("C", "circuit"), ("G", "glass")],
    ),
    (
        "route_remote_orderer",
        1,
        &["TGT", "TCT", "TWT"],
        &[
            ("T", "plate_titanium"),
            ("C", "circuit"),
            ("G", "glass"),
            ("W", "wire"),
        ],
    ),
    (
        "dispatch_disk",
        2,
        &["T T", " C ", "T T"],
        &[("T", "plate_titanium"), ("C", "circuit")],
    ),
    (
        "freq_pouch",
        1,
        &["WCW", "TBT"],
        &[
            ("T", "plate_titanium"),
            ("C", "circuit"),
            ("W", "wire"),
            ("B", "chest"),
        ],
    ),
    (
        "container_lock",
        2,
        &[" I ", "IGI", "III"],
        &[("I", "iron_ingot"), ("G", "gear")],
    ),
    ("wrench", 1, &["I I", " I ", " I "], &[("I", "iron_ingot")]),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn control_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
