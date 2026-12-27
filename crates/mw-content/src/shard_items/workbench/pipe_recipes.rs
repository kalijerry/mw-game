//! 管件与抽取驱动的工作台配方（数量暂定）。
//!
//! 管子从蒸汽时代起用黄铜，带分向、过滤、限量的管件都拿基础物品管改；抽取的驱动件按
//! 手摇、发条、动力三步走。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "pipe_check",
        4,
        &["QQQ", " I "],
        &[("Q", "pipe"), ("I", "iron_ingot")],
    ),
    (
        "pipe_fork",
        2,
        &[" Q ", "QVQ"],
        &[("Q", "pipe"), ("V", "part_valve")],
    ),
    (
        "pipe_filter",
        2,
        &["QMQ", " R "],
        &[("Q", "pipe"), ("M", "part_mesh"), ("R", "iron_rod")],
    ),
    (
        "pipe_limiter",
        2,
        &["QGQ", " M "],
        &[("Q", "pipe"), ("G", "gear"), ("M", "part_mesh")],
    ),
    (
        "pipe_sorter",
        1,
        &["RBR", "QVQ"],
        &[
            ("Q", "pipe"),
            ("V", "part_valve"),
            ("R", "iron_rod"),
            ("B", "plate_brass"),
        ],
    ),
    (
        "pipe_extractor",
        1,
        &["QB", " H"],
        &[
            ("Q", "pipe"),
            ("B", "plate_brass"),
            ("H", "part_extract_head"),
        ],
    ),
    (
        "inline_filter",
        1,
        &["BRB", "RQR", "BRB"],
        &[("Q", "pipe"), ("R", "iron_rod"), ("B", "plate_brass")],
    ),
    (
        "inline_regulator",
        1,
        &["BGB", "GQG", "BGB"],
        &[("Q", "pipe"), ("G", "gear"), ("B", "plate_brass")],
    ),
    (
        "inline_splitter",
        1,
        &["BQB", "QGQ", "BQB"],
        &[("Q", "pipe"), ("G", "gear"), ("B", "plate_brass")],
    ),
    (
        "inline_recipe_filter",
        1,
        &["BCB", "RQR", "BRB"],
        &[
            ("Q", "pipe"),
            ("R", "iron_rod"),
            ("B", "plate_brass"),
            ("C", "circuit"),
        ],
    ),
    (
        "disposal_bin",
        1,
        &["C C", "CGC", "CCC"],
        &[("C", "cobble"), ("G", "gear")],
    ),
    (
        "disposal_sink",
        1,
        &["C C", "CQC", "CCC"],
        &[("C", "cobble"), ("Q", "pipe")],
    ),
    (
        "hand_crank",
        1,
        &["SS ", " R ", " I "],
        &[("S", "stick"), ("R", "iron_rod"), ("I", "iron_ingot")],
    ),
    (
        "clockwork_box",
        1,
        &["PGP", "GSG", "PGP"],
        &[("P", "iron_plate"), ("G", "gear"), ("S", "part_spring")],
    ),
    (
        "small_driver",
        1,
        &["BWB", "GSG", "BWB"],
        &[
            ("B", "plate_brass"),
            ("W", "wire"),
            ("G", "gear"),
            ("S", "drive_shaft"),
        ],
    ),
    (
        "transfer_node",
        1,
        &["BQB", " S ", "BHB"],
        &[
            ("B", "plate_brass"),
            ("Q", "pipe"),
            ("S", "drive_shaft"),
            ("H", "part_extract_head"),
        ],
    ),
    (
        "transfer_retriever",
        1,
        &["BHB", " S ", "BQB"],
        &[
            ("B", "plate_brass"),
            ("Q", "pipe"),
            ("S", "drive_shaft"),
            ("H", "part_extract_head"),
        ],
    ),
    (
        "transfer_node_near",
        1,
        &[" G ", "VNV"],
        &[("G", "gear"), ("V", "part_valve"), ("N", "transfer_node")],
    ),
    (
        "transfer_node_even",
        1,
        &["VMV", " N "],
        &[
            ("M", "part_mesh"),
            ("V", "part_valve"),
            ("N", "transfer_node"),
        ],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn pipe_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
