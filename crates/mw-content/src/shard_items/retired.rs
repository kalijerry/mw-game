//! 只在分片数据里保留、不再登记成物品的键。
//!
//! 这些条目和别的物品重复，玩家永远拿不到（项目主人 2026-12-24 同意删除）。
//! 分片数据和作物代号（`base:crop_*`）照旧给规则库读。

/// 作物条目：玩家拿到和种下的是种子与收获物。
const CROPS: &[&str] = &[
    "wheat", "rye", "rice", "maize", "carrot", "cabbage", "potato", "bean", "pumpkin", "tomato",
    "chili", "melon", "berry", "fiber", "coffee", "tea", "hops", "grape", "cane", "flax", "bamboo",
    "cactus", "glowcap", "cocoa", "peanut", "cucumber", "garlic", "leek", "beet", "barley",
    "cotton", "sunseed", "herb", "shroom",
];

/// 已有同用途的物品：多用扳手、各材质的剑、分档镰刀、空白蓝图与蓝图纸。
const OTHERS: &[&str] = &["tool_wrench", "tool_sword", "tool_sickle", "blueprint"];

/// 全部停用键；设计清单的验收把它们仍算作登记过。
pub fn retired_keys() -> impl Iterator<Item = String> {
    CROPS
        .iter()
        .map(|crop| format!("crop_{crop}"))
        .chain(OTHERS.iter().map(|key| (*key).to_owned()))
}

pub(super) fn is_retired(key: &str) -> bool {
    OTHERS.contains(&key)
        || key
            .strip_prefix("crop_")
            .is_some_and(|crop| CROPS.contains(&crop))
}
