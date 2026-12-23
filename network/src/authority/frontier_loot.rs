//! `"frontier"` 预设下的高塔/地牢宝箱战利品查询与可选扩展方块查表辅助（独立服务端入口）。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::BTreeMap;

/// 仅在 `"frontier"` 预设下查询 Tier 1B 高塔宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_tower_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::tower_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询 Tier 2 地牢宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_dungeon_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::dungeon_chest_loot(seed, mw_sites::SITE_VERSION, site_id, archetype, room_tag)
    } else {
        Vec::new()
    }
}

/// 为生成器注册 `mw-sites` 必需及宿主已存在的全部可选扩展方块，返回按名索引的编号表。
pub(in crate::authority) fn collect_site_ids(
    original: &mut Registry,
    registry: &Registry,
) -> Result<BTreeMap<&'static str, BlockId>, String> {
    let mut ids = BTreeMap::new();
    for &name in mw_sites::EXTRA_BLOCKS
        .iter()
        .chain(mw_sites::OPTIONAL_BLOCKS.iter())
    {
        if original.lookup(name).is_none() && registry.lookup(name).is_some() {
            original.register(BlockDef::solid(name, 1))?;
        }
        if let Some(id) = original.lookup(name) {
            ids.insert(name, id);
        }
    }
    Ok(ids)
}
