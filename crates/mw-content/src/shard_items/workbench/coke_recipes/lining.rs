//! 耐火材料与炉衬（暂定）：黏土破碎成耐火黏土，土窑烧熟料，压坯后进耐火窑（见 `data/coke_chem.json`），
//! 再砌成小冶炼炉的炉衬。炉衬装上不消耗，最高一档决定目标炉温上限。

use serde_json::{json, Value};

use crate::shard_items::balance::PROVISIONAL_PREFIX;

/// `(编号, 工位, 产物与件数, 配料, 毫秒, 能耗)`。
pub(super) type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
    u64,
    u64,
);

/// 料和成品都登记过的行转成配方。
pub(super) fn rows(list: &[Row], exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    list.iter()
        .filter(|(_, _, out, inputs, ..)| exists(out.0) && inputs.iter().all(|(k, _)| exists(k)))
        .map(|&(id, station, out, inputs, time_ms, energy)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|(k, n)| json!({"item": k, "count": n}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}{id}"), "station": station,
                "output": {"item": out.0, "count": out.1}, "inputs": inputs,
                "time_ms": time_ms, "energy": energy})
        })
        .collect()
}

/// 洗煤和耐火材料的中间料：编号、中文名、颜色。硅砖、镁砖也是炉子的砌料。
const ITEMS: [(&str, &str, u32); 8] = [
    ("washed_coal", "洗精煤", 0x2E_2E_34),
    ("fireclay", "耐火黏土", 0xB9_9A_78),
    ("grog", "耐火熟料", 0xC9_B4_90),
    ("green_fireclay_brick", "黏土砖坯", 0xAD_8E_70),
    ("green_silica_brick", "硅砖坯", 0xC8_C4_B4),
    ("silica_brick", "硅砖", 0xE4_DE_C8),
    ("magnesia", "镁砂", 0xD8_D0_C0),
    ("magnesia_brick", "镁砖", 0x6E_5A_46),
];

/// 追加到物品表的中间料行。
pub(in crate::shard_items) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|(key, name, color)| {
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": crate::shard_items::DEFAULT_STACK, "color": color})
        })
        .collect()
}

const ROWS: &[Row] = &[
    (
        "fireclay",
        "crusher",
        ("fireclay", 2),
        &[("clay", 2)],
        3000,
        60,
    ),
    (
        "grog",
        "earth_kiln",
        ("grog", 2),
        &[("fireclay", 2)],
        8000,
        0,
    ),
    (
        "green_fireclay_brick",
        "assembler",
        ("green_fireclay_brick", 4),
        &[("grog", 2), ("fireclay", 2)],
        4000,
        80,
    ),
    (
        "green_silica_brick",
        "assembler",
        ("green_silica_brick", 4),
        &[("sand", 4), ("limestone", 1)],
        4000,
        80,
    ),
    (
        "refractory_brick_fired",
        "assembler",
        ("refractory_brick", 4),
        &[("firebrick", 2), ("brick", 2)],
        4000,
        80,
    ),
    (
        "liner_t1",
        "assembler",
        ("liner_t1", 1),
        &[("firebrick", 8), ("iron_plate", 2)],
        6000,
        120,
    ),
    (
        "liner_t2",
        "assembler",
        ("liner_t2", 1),
        &[("silica_brick", 8), ("iron_plate", 2)],
        6000,
        120,
    ),
    (
        "liner_t3",
        "assembler",
        ("liner_t3", 1),
        &[("magnesia_brick", 8), ("iron_plate", 2)],
        6000,
        120,
    ),
];

/// 缺任何一种料或成品的那条不给。
pub(super) fn lining_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows(ROWS, exists)
}
