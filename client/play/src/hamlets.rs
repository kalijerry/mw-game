//! 自然小村在单机宿主里的接线：生成器接上小村，玩家走近时让村民住进去。
//!
//! 选址与布局在 `mw-hamlet`。每座村子只住一次，记在村庄存档里。

/// 仅在 `"frontier"` 预设下查询小屋宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_hut_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::hut_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询高塔宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_tower_loot(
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

/// 仅在 `"frontier"` 预设下查询地牢宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_dungeon_loot(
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

/// 仅在 `"frontier"` 预设下查询奇观宝箱的确定性战利品（挂载空或注入 `SitePackExt`）。
#[allow(dead_code)]
pub(crate) fn frontier_wonder_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
    ext: &mw_sites::SitePackExt,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::wonder_chest_loot_with_ext(
            seed,
            mw_sites::SITE_VERSION,
            site_id,
            archetype,
            room_tag,
            ext,
        )
    } else {
        Vec::new()
    }
}
