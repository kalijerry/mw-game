//! Tier 0 奇观与跨维度遗构的纯确定性宝箱战利品表。
//!
//! 全部默认物品键严格来自底座 `mw-sandbox/data/themes/*.json` 清单；
//! 可选玩法包可通过 [`SitePackExt`] 在 [`wonder_chest_loot_with_ext`] 中叠加额外掉落。

use crate::ext::SitePackExt;
use crate::loot_huts::LootEntry;
use mw_worldgen::hash::{below, hash3_versioned};

/// 洞穹嵌套地下石城议事圆堡主藏宝室箱标签。
pub const CHEST_CITADEL_TREASURY: u16 = 0x301;
/// 洞穹嵌套地下石城弧形街廊补给箱标签。
pub const CHEST_CITADEL_BARRACKS: u16 = 0x302;
/// 风蚀贸易拱门驿站旅人石窟箱标签。
pub const CHEST_ARCH_INN: u16 = 0x303;
/// 风蚀贸易拱门驿站商队货箱标签。
pub const CHEST_ARCH_CARGO: u16 = 0x304;
/// 古日冕共鸣石环地下星图密室封存宝箱标签。
pub const CHEST_RING_VAULT: u16 = 0x305;
/// 维度裂隙方尖碑基座遗物箱标签。
pub const CHEST_OBELISK_RELIC: u16 = 0x306;

const WONDER_LOOT_SALT: u32 = 0x574E_0000;

fn pick_range(
    seed: i64,
    version: u32,
    site_id: u64,
    archetype: u16,
    tag: u16,
    slot: u32,
    bounds: [u8; 2],
) -> u8 {
    let [min, max] = bounds;
    let span = u64::from(max.saturating_sub(min)) + 1;
    let h = hash3_versioned(
        version,
        seed,
        WONDER_LOOT_SALT + slot + u32::from(archetype) * 59 + u32::from(tag) * 19,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    min + below(h, span) as u8
}

fn pick_one(
    seed: i64,
    version: u32,
    site_id: u64,
    archetype: u16,
    tag: u16,
    slot: u32,
    pool: &[&'static str],
) -> &'static str {
    let h = hash3_versioned(
        version,
        seed,
        WONDER_LOOT_SALT + 0x160 + slot + u32::from(archetype) * 67 + u32::from(tag) * 29,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    pool[below(h, pool.len() as u64) as usize]
}

fn entry(item: &'static str, count: u8) -> LootEntry {
    LootEntry { item, count }
}

/// 纯确定性计算奇观宝箱基础战利品；相同输入在单机与独立服务端结果恒等。
pub fn wonder_chest_loot(
    seed: i64,
    version: u32,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
) -> Vec<LootEntry> {
    let q = |slot: u32, lo: u8, hi: u8| {
        pick_range(seed, version, site_id, archetype, room_tag, slot, [lo, hi])
    };
    let p = |slot: u32, pool: &[&'static str]| {
        pick_one(seed, version, site_id, archetype, room_tag, slot, pool)
    };
    match room_tag {
        CHEST_CITADEL_TREASURY => vec![
            entry("iron_block", q(1, 2, 4)),
            entry("copper_block", q(2, 1, 3)),
            entry("iron_ingot", q(3, 6, 12)),
            entry("deep_stone", q(4, 12, 24)),
            entry("lantern", q(5, 2, 4)),
            entry(p(6, &["iron_pick", "iron_axe", "frame_pack"]), 1),
        ],
        CHEST_CITADEL_BARRACKS => vec![
            entry("coal_block", q(1, 1, 2)),
            entry("iron_ingot", q(2, 3, 7)),
            entry("torch", q(3, 6, 14)),
            entry("roast_meat", q(4, 3, 6)),
            entry(p(5, &["ladder_wood", "glow_fern", "cobble"]), q(6, 4, 10)),
        ],
        CHEST_ARCH_INN => vec![
            entry("roast_meat", q(1, 3, 6)),
            entry("cooked_fish", q(2, 2, 5)),
            entry("bucket_water", 1),
            entry(p(3, &["cloth_orange", "cloth_red"]), q(4, 3, 7)),
            entry("lantern", q(5, 1, 2)),
        ],
        CHEST_ARCH_CARGO => vec![
            entry("sandstone", q(1, 12, 24)),
            entry("copper_ingot", q(2, 4, 10)),
            entry("iron_ingot", q(3, 3, 8)),
            entry("cloth_orange", q(4, 2, 6)),
            entry(p(5, &["bronze_bell", "frame_pack", "bucket"]), 1),
        ],
        CHEST_RING_VAULT => vec![
            entry("copper_block", q(1, 2, 4)),
            entry("iron_block", q(2, 1, 3)),
            entry("quartz", q(3, 4, 10)),
            entry("limestone", q(4, 8, 16)),
            entry("glass", q(5, 4, 10)),
            entry(
                p(
                    6,
                    &[
                        "specialty_frost_moss",
                        "specialty_resin_vine",
                        "specialty_red_crystal",
                    ],
                ),
                q(7, 2, 5),
            ),
        ],
        CHEST_OBELISK_RELIC => vec![
            entry("volcanic_glass", q(1, 4, 10)),
            entry("cooled_basalt", q(2, 8, 16)),
            entry("ore_tungsten", q(3, 2, 5)),
            entry("ore_sulfur", q(4, 3, 7)),
            entry("iron_block", q(5, 1, 3)),
            entry(p(6, &["iron_pick", "frame_pack", "quartz"]), q(7, 1, 4)),
        ],
        _ => vec![
            entry("iron_block", 1),
            entry("lantern", q(1, 1, 3)),
            entry("quartz", q(2, 2, 6)),
            entry("iron_ingot", q(3, 3, 8)),
        ],
    }
}

/// 在纯底座奇观战利品结果上叠加可选 [`SitePackExt`] 回调。
pub fn wonder_chest_loot_with_ext(
    seed: i64,
    version: u32,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
    ext: &SitePackExt,
) -> Vec<LootEntry> {
    let base = wonder_chest_loot(seed, version, site_id, archetype, room_tag);
    ext.apply_loot(room_tag, seed, version, site_id, base)
}
