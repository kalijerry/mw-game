//! 魔法刻印、区域器具和祭坛件的工作台配方（数量暂定）。
//!
//! 刻印在空白符文上加一样对应的料；区域器具在机框里装一样对应的料。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    ("rune_blank", 2, &["SS", "SS"], &[("S", "stone")]),
    (
        "sigil_haste",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "gear"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "sigil_compress",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "iron_plate"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "sigil_light",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "torch"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "sigil_grow",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "bone_meal"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "sigil_water",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "bucket"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "sigil_swim",
        1,
        &[" X ", "SRS", " S "],
        &[("X", "rope"), ("S", "stone"), ("R", "rune_blank")],
    ),
    (
        "area_grower",
        1,
        &["IXI", "ICI", "III"],
        &[("X", "sigil_grow"), ("I", "iron_plate"), ("C", "circuit")],
    ),
    (
        "area_placer",
        1,
        &["IXI", "ICI", "III"],
        &[("X", "chest"), ("I", "iron_plate"), ("C", "circuit")],
    ),
    (
        "area_leveler",
        1,
        &["IXI", "ICI", "III"],
        &[("X", "cobble"), ("I", "iron_plate"), ("C", "circuit")],
    ),
    (
        "life_altar_portable",
        1,
        &["CCC", "CAC", "CCC"],
        &[("C", "cloth"), ("A", "life_altar_core_t1")],
    ),
    (
        "life_altar_rune_orb",
        1,
        &[" G ", "GRG", " G "],
        &[("G", "glass"), ("R", "rune_blank")],
    ),
    (
        "life_altar_rune_capacity",
        1,
        &[" P ", "PRP", " P "],
        &[("P", "plate_bronze"), ("R", "rune_blank")],
    ),
    (
        "life_altar_rune_speed",
        1,
        &[" B ", "BRB", " B "],
        &[("B", "plate_brass"), ("R", "rune_blank")],
    ),
    (
        "life_altar_core_t2",
        1,
        &["SPS", "PCP", "SPS"],
        &[
            ("S", "stone"),
            ("P", "plate_steel"),
            ("C", "life_altar_core_t1"),
        ],
    ),
    (
        "life_altar_core_t3",
        1,
        &["SPS", "PCP", "SPS"],
        &[
            ("S", "stone"),
            ("P", "plate_titanium"),
            ("C", "life_altar_core_t2"),
        ],
    ),
    (
        "charm_nourish",
        1,
        &[" R ", "RWR", " R "],
        &[("R", "rope"), ("W", "bread")],
    ),
    (
        "charm_reach",
        1,
        &[" R ", "RWR", " R "],
        &[("R", "rope"), ("W", "iron_rod")],
    ),
    (
        "bag_pouch",
        1,
        &["R R", "C C", "CCC"],
        &[("R", "rope"), ("C", "cloth")],
    ),
    (
        "parcel_packer",
        1,
        &["PCP", "PHP", "PPP"],
        &[("P", "plank"), ("C", "cloth"), ("H", "chest")],
    ),
    (
        "parcel_unpacker",
        1,
        &["PPP", "PHP", "PCP"],
        &[("P", "plank"), ("C", "cloth"), ("H", "chest")],
    ),
    (
        "crafting_crate",
        1,
        &["IGI", "PHP", "IPI"],
        &[
            ("I", "iron_plate"),
            ("G", "gear"),
            ("P", "plank"),
            ("H", "chest"),
        ],
    ),
    (
        "essence_tank_linked",
        1,
        &["WCW", "WTW"],
        &[("W", "wire"), ("C", "circuit"), ("T", "essence_tank")],
    ),
    (
        "essence_mirror",
        1,
        &["GGG", "GTG", "GGG"],
        &[("G", "glass"), ("T", "essence_tank")],
    ),
    (
        "node_tuner_cap",
        1,
        &[" G ", "ITI"],
        &[("G", "glass"), ("I", "iron_ingot"), ("T", "essence_tank")],
    ),
    (
        "node_tuner_regen",
        1,
        &["ITI", " G "],
        &[("G", "glass"), ("I", "iron_ingot"), ("T", "essence_tank")],
    ),
    (
        "augment_pod",
        1,
        &["IGI", "GCG", "III"],
        &[("I", "iron_plate"), ("G", "glass"), ("C", "circuit")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn magic_tool_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
