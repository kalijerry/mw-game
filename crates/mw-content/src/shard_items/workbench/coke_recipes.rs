//! 洗煤、研磨球、矿渣混凝土和冶炼烟尘的物品配方（暂定）。焦炉与炼钢的流体工序在 `data/coke_chem.json`。

use serde_json::{json, Value};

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

/// 熄焦、烧结和烘坯的中间料：编号、中文名、颜色。
const ITEMS: [(&str, &str, u32); 3] = [
    ("hot_coke", "红焦", 0xC2_4A_24),
    ("sinter", "烧结矿", 0x7A_4A_3A),
    ("dried_fireclay_brick", "干砖坯", 0xBE_A4_84),
];

/// 追加到物品表的中间料行，含 [`lining`] 的。
pub(in crate::shard_items) fn item_rows() -> Vec<Value> {
    let mut list = lining::item_rows();
    list.extend(ITEMS.iter().map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material",
               "max_stack": crate::shard_items::DEFAULT_STACK, "color": color})
    }));
    list
}

/// 本文件和 [`lining`] 的全部配方；缺任何一种料或成品的那条不给。
pub(super) fn coke_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [rows(ROWS, exists), lining::lining_recipes(exists)].concat()
}
