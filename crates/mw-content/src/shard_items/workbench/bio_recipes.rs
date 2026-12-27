//! 鱼塘、培养缸、基因设备和温室等生物器具的工作台配方（数量暂定）。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    (
        "tool_grafter",
        1,
        &["I ", " S"],
        &[("I", "iron_ingot"), ("S", "stick")],
    ),
    (
        "feed_mix",
        2,
        &["FGF"],
        &[("F", "fiber"), ("G", "produce_maize")],
    ),
    (
        "feeder_t1",
        1,
        &["P P", "PBP", "III"],
        &[("P", "plank"), ("B", "bucket"), ("I", "iron_plate")],
    ),
    (
        "collector_t1",
        1,
        &["P P", "IHI", "III"],
        &[("P", "plank"), ("H", "bucket"), ("I", "iron_ingot")],
    ),
    (
        "fish_trap",
        1,
        &["SRS", "R R", "SRS"],
        &[("S", "stick"), ("R", "rope")],
    ),
    (
        "fish_pond_t1",
        1,
        &["C C", "CBC", "CCC"],
        &[("C", "cobble"), ("B", "bucket")],
    ),
    (
        "fish_pond_t3",
        1,
        &["S S", "SPS", "SSS"],
        &[("S", "plate_steel"), ("P", "fish_pond_t1")],
    ),
    (
        "sap_tap",
        2,
        &["II ", " B "],
        &[("I", "iron_ingot"), ("B", "bucket")],
    ),
    (
        "rain_catcher",
        1,
        &["P P", "PBP", "S S"],
        &[("P", "plank"), ("B", "bucket"), ("S", "stick")],
    ),
    (
        "nursery_t2",
        1,
        &["GGG", "PSP", "III"],
        &[
            ("G", "glass"),
            ("P", "plank"),
            ("S", "sand"),
            ("I", "iron_plate"),
        ],
    ),
    (
        "composter",
        1,
        &["P P", "S S", "PPP"],
        &[("S", "stick"), ("P", "plank")],
    ),
    (
        "feast_table",
        1,
        &["CCC", "PPP", "S S"],
        &[("C", "cloth"), ("P", "plank"), ("S", "stick")],
    ),
    (
        "dining_table",
        1,
        &["PPP", "SPS"],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "cabinet",
        1,
        &["PPP", "PIP", "PPP"],
        &[("P", "plank"), ("I", "iron_ingot")],
    ),
    (
        "farm_frame",
        4,
        &["SPS", "S S", "SPS"],
        &[("S", "stick"), ("P", "plank")],
    ),
    (
        "apiary_wood",
        1,
        &["PPP", "SSS", "PPP"],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "culture_medium",
        4,
        &["BSB"],
        &[("B", "bone_meal"), ("S", "sand")],
    ),
    (
        "ferment_vat",
        1,
        &["IGI", "P P", "PPP"],
        &[("I", "iron_plate"), ("G", "glass"), ("P", "plank")],
    ),
    (
        "incubator_t2",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_aluminum"),
            ("G", "glass"),
            ("X", "bucket"),
            ("C", "circuit"),
        ],
    ),
    (
        "culture_vat_t3",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_titanium"),
            ("G", "glass"),
            ("X", "ferment_vat"),
            ("C", "circuit"),
        ],
    ),
    (
        "sampler_t2",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_aluminum"),
            ("G", "glass"),
            ("X", "iron_rod"),
            ("C", "circuit"),
        ],
    ),
    (
        "gene_bank_t2",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_aluminum"),
            ("G", "glass"),
            ("X", "chest"),
            ("C", "circuit"),
        ],
    ),
    (
        "injector_t2",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_aluminum"),
            ("G", "glass"),
            ("X", "rod_steel"),
            ("C", "circuit"),
        ],
    ),
    (
        "acclimator_t3",
        1,
        &["PGP", "PXP", "PCP"],
        &[
            ("P", "plate_titanium"),
            ("G", "glass"),
            ("X", "gear"),
            ("C", "circuit"),
        ],
    ),
    (
        "greenhouse_t3",
        1,
        &["GGG", "GCG", "AAA"],
        &[("G", "glass"), ("C", "circuit"), ("A", "plate_aluminum")],
    ),
    (
        "greenhouse_t4",
        1,
        &["TCT", "TBT", "TTT"],
        &[
            ("T", "plate_titanium"),
            ("C", "circuit"),
            ("B", "greenhouse_t3"),
        ],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn bio_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
