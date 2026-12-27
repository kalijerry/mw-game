//! 洗煤、研磨球、矿渣混凝土和冶炼烟尘的物品配方（暂定）。焦炉与炼钢的流体工序在 `data/coke_chem.json`。

use serde_json::Value;

pub(in crate::shard_items) mod lining;

use lining::{rows, Row};

const ROWS: &[Row] = &[
    // (编号, 工位, 产物, 配料, 毫秒, 能耗)
    (
        "wash_coal",
        "washer_t1",
        ("washed_coal", 4),
        &[("coal", 5)],
        4000,
        80,
    ),
    (
        "grinding_ball",
        "former_t1",
        ("grinding_ball", 4),
        &[("ingot_steel", 1)],
        3000,
        60,
    ),
    (
        "ball_mill_iron",
        "crusher",
        ("iron_dust", 20),
        &[("iron_ore", 8), ("grinding_ball", 1)],
        8000,
        160,
    ),
    (
        "ball_mill_copper",
        "crusher",
        ("copper_dust", 20),
        &[("copper_ore", 8), ("grinding_ball", 1)],
        8000,
        160,
    ),
    (
        "slag_concrete",
        "assembler",
        ("concrete", 16),
        &[("slag", 4), ("cobble", 4)],
        4000,
        80,
    ),
    (
        "soot_carbon",
        "assembler",
        ("powder_carbon", 1),
        &[("soot", 4)],
        4000,
        80,
    ),
];

/// 本文件和 [`lining`] 的全部配方；缺任何一种料或成品的那条不给。
pub(super) fn coke_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [rows(ROWS, exists), lining::lining_recipes(exists)].concat()
}
