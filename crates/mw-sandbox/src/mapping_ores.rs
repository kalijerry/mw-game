//! 扩展本土、外域矿石与碎石带矿团的掉落及反向放置映射表。
//!
//! 保留 [`crate::mapping::RENAMED`] 既有 33 项行为不变；本模块收口 13 种扩展矿石
//! 及 `clump_ore_{a,b,c,d}` 稳定主键（参见决策 0014 D5）。

/// `(方块名, 物品名, 能否反向放置)`：13 种扩展本土与外域矿石的稳定对应。
pub const EXTENDED_ORES: [(&str, &str, bool); 14] = [
    ("base:ore_sulfur", "ore_sulfur", true),
    ("base:ore_gold", "ore_gold", true),
    ("base:ore_lead", "ore_lead", true),
    ("base:ore_silver", "ore_silver", true),
    ("base:ore_bauxite", "ore_bauxite", true),
    ("base:ore_chromium", "ore_chromium", true),
    ("base:ore_uranium", "ore_uranium", true),
    ("base:ore_titanium", "ore_titanium", true),
    ("base:ore_tungsten", "ore_tungsten", true),
    ("base:ore_iridium", "ore_iridium", true),
    ("base:ore_reef_crystal", "ore_reef_crystal", true),
    ("base:ore_reef_slag", "ore_reef_slag", true),
    ("base:ore_fluorite", "ore_fluorite", true),
    ("base:ore_apatite", "ore_apatite", true),
];

/// `(方块名, 物品名, 能否反向放置)`：碎石带四类矿团主键（以运行时命名为准）。
pub const CLUMP_ORES: [(&str, &str, bool); 4] = [
    ("base:clump_ore_a", "clump_ore_a", true),
    ("base:clump_ore_b", "clump_ore_b", true),
    ("base:clump_ore_c", "clump_ore_c", true),
    ("base:clump_ore_d", "clump_ore_d", true),
];

/// 历史分片别名到运行时稳定主键的归一化表（决策 0014 D5）。
pub const LEGACY_CLUMP_ALIASES: [(&str, &str); 4] = [
    ("base:ore_clump_a", "base:clump_ore_a"),
    ("base:ore_clump_b", "base:clump_ore_b"),
    ("base:ore_clump_c", "base:clump_ore_c"),
    ("base:ore_clump_d", "base:clump_ore_d"),
];

/// 把历史矿团别名（`base:ore_clump_*`）归一化为运行时稳定主键（`base:clump_ore_*`）。
pub fn canonical_ore_block(block: &str) -> &str {
    LEGACY_CLUMP_ALIASES
        .iter()
        .find(|(old, _)| *old == block)
        .map_or(block, |(_, now)| *now)
}

/// 按方块名查询扩展矿石或矿团映射，返回 `(物品名, 能否反向放置)`。
pub fn lookup_item(block: &str) -> Option<(&'static str, bool)> {
    let key = canonical_ore_block(block);
    EXTENDED_ORES
        .iter()
        .chain(CLUMP_ORES.iter())
        .find(|(b, _, _)| *b == key)
        .map(|(_, item, place)| (*item, *place))
}

/// 按物品名反查可放置的扩展矿石或矿团方块名。
pub fn lookup_block(item: &str) -> Option<&'static str> {
    EXTENDED_ORES
        .iter()
        .chain(CLUMP_ORES.iter())
        .find(|(_, i, place)| *place && *i == item)
        .map(|(b, _, _)| *b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::{block_for_item, drop_for_block, item_for_block};
    use mw_world::{BlockDef, Registry};

    #[test]
    fn extended_and_clump_ores_map_bidirectionally_and_normalize_aliases() {
        let mut catalog = mw_items::Catalog::default();
        crate::append_items(&mut catalog).unwrap();
        let mut extra_items = Vec::new();
        for (_, item, _) in EXTENDED_ORES.iter().chain(CLUMP_ORES.iter()) {
            if matches!(*item, "ore_sulfur" | "ore_tungsten") {
                continue;
            }
            extra_items.push(format!(
                r#"{{"key":"{item}","name":"{item}","category":"block","max_stack":64,"color":1}}"#
            ));
        }
        let json = format!(r#"{{"items":[{}]}}"#, extra_items.join(","));
        catalog.append(&json, r#"{"recipes":[]}"#).unwrap();
        let items = catalog.build().unwrap().0;
        let mut blocks = Registry::new();
        for (block, _, _) in EXTENDED_ORES.iter().chain(CLUMP_ORES.iter()) {
            blocks.register(BlockDef::solid(block, 1)).unwrap();
        }
        for &(block, item, place) in EXTENDED_ORES.iter().chain(CLUMP_ORES.iter()) {
            assert_eq!(lookup_item(block), Some((item, place)));
            assert_eq!(item_for_block(&items, block).as_deref(), Some(item));
            assert_eq!(drop_for_block(&items, block).as_deref(), Some(item));
            assert_eq!(block_for_item(&blocks, item).as_deref(), Some(block));
        }
        for &(old, now) in &LEGACY_CLUMP_ALIASES {
            assert_eq!(canonical_ore_block(old), now);
            assert_eq!(
                item_for_block(&items, old).as_deref(),
                now.strip_prefix("base:")
            );
        }
    }
}
