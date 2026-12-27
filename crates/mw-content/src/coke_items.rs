//! 蒸汽时代的焦化与炼钢设备（数量暂定）：方块、物品和装配配方。工序在 `data/coke_chem.json`。
//!
//! 每种炉子用哪种耐火砖砌，决定要先做出什么：焦炉和高炉用黏土砖，热风炉和酸性转炉用硅砖，碱性转炉用镁砖。
//! 砌什么砖决定能吹什么料：硅砖衬只吃脱过硫的铁水，镁砖衬配石灰石直接吃高炉铁水。
//! 炉衬砌进炉体后不磨损。

use crate::whole_machines::{Entry, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 14] = [
    ("coke_oven", "焦炉", &[("firebrick", 24), ("iron_plate", 8)]),
    (
        "gas_boiler",
        "煤气锅炉",
        &[("firebrick", 8), ("plate_brass", 8), ("pipe", 4)],
    ),
    ("tunnel_kiln", "耐火窑", &[("brick", 24), ("iron_plate", 8)]),
    (
        "hot_stove",
        "热风炉",
        &[("silica_brick", 24), ("plate_brass", 8), ("pipe", 4)],
    ),
    (
        "iron_blast_furnace",
        "炼铁高炉",
        &[("firebrick", 48), ("iron_plate", 16), ("pipe", 8)],
    ),
    (
        "desulfur_ladle",
        "脱硫铁水包",
        &[("firebrick", 16), ("iron_plate", 8)],
    ),
    (
        "steel_converter",
        "碱性转炉",
        &[
            ("magnesia_brick", 24),
            ("plate_brass", 16),
            ("gear_brass", 4),
        ],
    ),
    (
        "acid_converter",
        "酸性转炉",
        &[("silica_brick", 24), ("iron_plate", 16), ("pipe", 4)],
    ),
    (
        "quench_tower",
        "湿熄焦塔",
        &[("brick", 16), ("pipe", 4), ("iron_plate", 8)],
    ),
    (
        "dry_quencher",
        "干熄焦罐",
        &[("firebrick", 32), ("plate_brass", 16), ("pipe", 8)],
    ),
    (
        "gas_scrubber",
        "煤气洗涤塔",
        &[("plate_brass", 16), ("iron_plate", 8), ("pipe", 8)],
    ),
    (
        "sinter_machine",
        "烧结机",
        &[("firebrick", 16), ("iron_plate", 16), ("gear_brass", 4)],
    ),
    ("ingot_mould", "铸锭台", &[("brick", 8), ("iron_plate", 8)]),
    (
        "phosphorus_furnace",
        "黄磷电炉",
        &[("firebrick", 32), ("plate_steel", 16), ("cable_t3", 8)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
