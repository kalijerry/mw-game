//! Tier 2 立体地牢与经典遗迹变体的纯确定性宝箱战利品表。
//!
//! 全部默认物品键严格来自底座 `mw-sandbox/data/themes/*.json` 清单；
//! 单机与无窗口独立服务端共用 [`dungeon_chest_loot`]。

use crate::loot_huts::LootEntry;
use mw_worldgen::hash::{below, hash3_versioned};

/// 竖井废矿休息窝棚箱标签。
pub const CHEST_MINE_SHACK: u16 = 0x201;
/// 竖井废矿深层金库箱标签。
pub const CHEST_MINE_VAULT: u16 = 0x202;
/// 淹没引水渠水窖箱标签。
pub const CHEST_AQUEDUCT_CISTERN: u16 = 0x203;
/// 淹没引水渠沉没圆厅金库箱标签。
pub const CHEST_AQUEDUCT_VAULT: u16 = 0x204;
/// 菌光圣殿悬廊补给箱标签。
pub const CHEST_FUNGAL_GALLERY: u16 = 0x205;
/// 菌光圣殿祭坛主箱标签。
pub const CHEST_FUNGAL_ALTAR: u16 = 0x206;
/// 冰裂深渊侧室冰封箱标签。
pub const CHEST_GLACIAL_SIDE: u16 = 0x207;
/// 冰裂深渊深端主箱标签。
pub const CHEST_GLACIAL_CORE: u16 = 0x208;
/// 熔岩泵室冷却廊箱标签。
pub const CHEST_VOLCANIC_PUMP: u16 = 0x209;
/// 熔岩泵室核心熔腔主箱标签。
pub const CHEST_VOLCANIC_CORE: u16 = 0x20A;
/// 流沙陵墓翼室陪葬箱标签。
pub const CHEST_CATACOMB_CRYPT: u16 = 0x20B;
/// 流沙陵墓下沉密室主箱标签。
pub const CHEST_CATACOMB_VAULT: u16 = 0x20C;
/// 经典四层蛇形遗迹各层宝箱标签（第 1..=4 层）。
pub const CHEST_CLASSIC_T1: u16 = 0x211;
/// 经典四层蛇形遗迹第 2 层宝箱标签。
pub const CHEST_CLASSIC_T2: u16 = 0x212;
/// 经典四层蛇形遗迹第 3 层宝箱标签。
pub const CHEST_CLASSIC_T3: u16 = 0x213;
/// 经典四层蛇形遗迹第 4 层宝箱标签。
pub const CHEST_CLASSIC_T4: u16 = 0x214;

const DUNGEON_LOOT_SALT: u32 = 0x444E_0000;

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
        DUNGEON_LOOT_SALT + slot + u32::from(archetype) * 53 + u32::from(tag) * 17,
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
        DUNGEON_LOOT_SALT + 0x180 + slot + u32::from(archetype) * 61 + u32::from(tag) * 23,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    pool[below(h, pool.len() as u64) as usize]
}

fn entry(item: &'static str, count: u8) -> LootEntry {
    LootEntry { item, count }
}

/// 纯确定性计算地牢宝箱战利品；相同输入在单机与独立服务端结果恒等。
pub fn dungeon_chest_loot(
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
        CHEST_MINE_SHACK => vec![
            entry("coal", q(1, 5, 12)),
            entry("iron_ore", q(2, 3, 7)),
            entry("rail", q(3, 4, 10)),
            entry("torch", q(4, 4, 9)),
            entry(p(5, &["roast_meat", "berry", "ladder_wood"]), q(6, 2, 5)),
        ],
        CHEST_MINE_VAULT => vec![
            entry("iron_ingot", q(1, 4, 9)),
            entry("copper_ingot", q(2, 3, 8)),
            entry("cart", 1),
            entry("tnt", q(3, 1, 3)),
            entry("rail_booster", q(4, 2, 4)),
            entry(p(5, &["iron_pick", "iron_shovel", "iron_block"]), 1),
        ],
        CHEST_AQUEDUCT_CISTERN => vec![
            entry("glass", q(1, 4, 10)),
            entry("lantern", q(2, 1, 3)),
            entry("bucket", 1),
            entry(p(3, &["copper_ingot", "cooked_fish", "cobble"]), q(4, 3, 7)),
        ],
        CHEST_AQUEDUCT_VAULT => vec![
            entry("copper_block", q(1, 1, 3)),
            entry("iron_ingot", q(2, 4, 8)),
            entry("iron_block", q(3, 1, 2)),
            entry("bucket_water", 1),
            entry("glass", q(4, 6, 12)),
        ],
        CHEST_FUNGAL_GALLERY => vec![
            entry("specialty_resin_vine", q(1, 3, 7)),
            entry("glow_fern", q(2, 3, 8)),
            entry("spore_bulb", q(3, 2, 6)),
            entry(p(4, &["roast_meat", "lantern", "torch"]), q(5, 2, 5)),
        ],
        CHEST_FUNGAL_ALTAR => vec![
            entry("specialty_resin_vine", q(1, 4, 9)),
            entry("iron_block", q(2, 1, 2)),
            entry("glow_fern", q(3, 4, 10)),
            entry(p(4, &["iron_pick", "iron_axe", "frame_pack"]), 1),
            entry("roast_meat", q(5, 3, 6)),
        ],
        CHEST_GLACIAL_SIDE => vec![
            entry("specialty_frost_moss", q(1, 3, 7)),
            entry("ice", q(2, 6, 14)),
            entry("lantern", q(3, 1, 2)),
            entry("roast_meat", q(4, 2, 5)),
        ],
        CHEST_GLACIAL_CORE => vec![
            entry("specialty_frost_moss", q(1, 4, 8)),
            entry("iron_ingot", q(2, 5, 10)),
            entry("iron_block", q(3, 1, 2)),
            entry("snow", q(4, 8, 16)),
            entry(p(5, &["iron_pick", "torch", "quartz"]), q(6, 1, 4)),
        ],
        CHEST_VOLCANIC_PUMP => vec![
            entry("cooled_basalt", q(1, 8, 16)),
            entry("coal_block", q(2, 1, 3)),
            entry("sulfur", q(3, 4, 9)),
            entry("bucket_water", 1),
        ],
        CHEST_VOLCANIC_CORE => vec![
            entry("volcanic_glass", q(1, 4, 10)),
            entry("iron_block", q(2, 1, 3)),
            entry("coal_block", q(3, 1, 2)),
            entry(p(4, &["ore_sulfur", "ore_tungsten", "quartz"]), q(5, 2, 5)),
            entry("iron_pick", 1),
        ],
        CHEST_CATACOMB_CRYPT => vec![
            entry("specialty_red_crystal", q(1, 2, 5)),
            entry("sandstone", q(2, 8, 16)),
            entry(p(3, &["cloth_white", "cloth_orange"]), q(4, 2, 6)),
            entry("copper_ingot", q(5, 3, 7)),
        ],
        CHEST_CATACOMB_VAULT => vec![
            entry("specialty_red_crystal", q(1, 3, 7)),
            entry("iron_ingot", q(2, 4, 8)),
            entry("lantern", q(3, 2, 4)),
            entry(p(4, &["iron_shovel", "iron_pick", "frame_pack"]), 1),
        ],
        CHEST_CLASSIC_T1 => vec![
            entry("torch", q(1, 4, 10)),
            entry("coal", q(2, 2, 6)),
            entry("stick", q(3, 2, 8)),
            entry("berry", q(4, 2, 5)),
        ],
        CHEST_CLASSIC_T2 => vec![
            entry("copper_ingot", q(1, 3, 8)),
            entry("torch", q(2, 4, 10)),
            entry("roast_meat", q(3, 2, 4)),
            entry(p(4, &["iron_ingot", "copper_pick"]), 1),
        ],
        CHEST_CLASSIC_T3 => vec![
            entry("iron_ingot", q(1, 2, 6)),
            entry("coal", q(2, 4, 10)),
            entry("glass", q(3, 3, 8)),
            entry(p(4, &["iron_shovel", "bucket"]), 1),
        ],
        CHEST_CLASSIC_T4 => vec![
            entry("iron_ingot", q(1, 6, 12)),
            entry("iron_block", q(2, 1, 2)),
            entry(p(3, &["iron_pick", "iron_axe", "frame_pack"]), 1),
            entry("roast_meat", q(4, 3, 6)),
        ],
        _ => vec![
            entry("cobble", q(1, 4, 8)),
            entry("torch", q(2, 3, 6)),
            entry("iron_ingot", q(3, 1, 3)),
        ],
    }
}
