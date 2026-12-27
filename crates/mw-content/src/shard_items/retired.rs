//! 只在分片数据里保留、不再登记成物品的键。
//!
//! 这些条目和别的物品重复、只是换档位，或升级对象并不存在，玩家永远拿不到
//! （项目主人 2026-12-24 同意删除重复项，物流件按 #4868 删）。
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

/// 物流里只换档位的主件（面件核心和泵核心只留一种，箱体框架和罐体衬层不再单做），
/// 以及单品库升级件（单品库没有方块）。
const LOGISTICS: &[&str] = &[
    "part_cover_core_t1",
    "part_cover_core_t2",
    "part_cover_core_t3",
    "part_pump_core_t1",
    "part_pump_core_t2",
    "part_pump_core_t3",
    "part_chest_frame_t0",
    "part_chest_frame_t1",
    "part_chest_frame_t2",
    "part_chest_frame_t3",
    "part_tank_liner_t0",
    "part_tank_liner_t1",
    "part_tank_liner_t2",
    "vault_upgrade_t0",
    "vault_upgrade_t1",
    "vault_upgrade_t2",
    "vault_upgrade_t3",
    "vault_upgrade_t4",
    "vault_upgrade_t5",
    "vault_upgrade_t6",
];

/// 模块工具里和铸造台重复的样板、铸模，以及没有来源和去处的碎片。
const TOOLING: &[&str] = &[
    "pattern_mattock",
    "pattern_cleaver",
    "mold_mattock",
    "mold_cleaver",
    "tool_shard",
];

/// 全部停用键；设计清单的验收把它们仍算作登记过。
pub fn retired_keys() -> impl Iterator<Item = String> {
    CROPS.iter().map(|crop| format!("crop_{crop}")).chain(
        OTHERS
            .iter()
            .chain(LOGISTICS)
            .chain(TOOLING)
            .map(|key| (*key).to_owned()),
    )
}

pub(super) fn is_retired(key: &str) -> bool {
    OTHERS.contains(&key)
        || LOGISTICS.contains(&key)
        || TOOLING.contains(&key)
        || key
            .strip_prefix("crop_")
            .is_some_and(|crop| CROPS.contains(&crop))
}
