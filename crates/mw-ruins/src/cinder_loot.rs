//! 炽隙要塞、堡垒遗迹（4 构型）战利品表与远古残骸深层分布权重确定性抽取。
//! 所有抽取仅依赖 [`Rolls`] 与显式键，无墙钟、无共享随机流。

use crate::cinder_sites::{BastionLayout, CinderSiteAnchor, CinderSiteKind};
use crate::loot::LootStack;
use crate::underground_loot::{roll_weighted_table, LootEntry, WeightedLootTable};
use crate::Rolls;
use mw_world::{BlockPos, Coord};

/// 炽隙顶阶锻造升阶模板。
pub const UPGRADE_TEMPLATE_ITEM: &str = "base:cinder_upgrade_template";
/// 炽隙深层防爆远古残骸。
pub const ANCIENT_DEBRIS_ITEM: &str = "base:ancient_debris";
/// 堡垒金块库核心物资。
pub const GOLD_BLOCK_ITEM: &str = "base:gold_block";

const fn entry(item: &'static str, weight: u32, min_count: u32, max_count: u32) -> LootEntry {
    LootEntry {
        item,
        weight,
        min_count,
        max_count,
    }
}

const CITADEL_BREW_ENTRIES: [LootEntry; 6] = [
    entry("base:cinder_wart", 260, 3, 7),
    entry("base:ember_rod", 180, 1, 3),
    entry("base:glow_dust", 200, 3, 8),
    entry("base:magma_cream", 150, 2, 5),
    entry("base:gold_ingot", 130, 2, 5),
    entry("base:fire_resist_brew", 80, 1, 1),
];

const CITADEL_GOLD_ENTRIES: [LootEntry; 6] = [
    entry("base:gold_ingot", 260, 3, 8),
    entry("base:amber_gem", 180, 1, 3),
    entry("base:cinder_wart", 190, 4, 9),
    entry("base:obsidian", 160, 2, 5),
    entry("base:saddle", 120, 1, 1),
    entry("base:iron_ingot", 90, 2, 6),
];

const BASTION_BRIDGE_ENTRIES: [LootEntry; 6] = [
    entry("base:gold_nugget", 240, 4, 10),
    entry("base:gold_ingot", 200, 2, 6),
    entry("base:blackstone", 190, 4, 10),
    entry("base:crossbow", 140, 1, 1),
    entry("base:arrow", 150, 4, 12),
    entry(UPGRADE_TEMPLATE_ITEM, 80, 1, 1),
];

const BASTION_STABLES_ENTRIES: [LootEntry; 6] = [
    entry("base:gold_ingot", 220, 2, 6),
    entry(GOLD_BLOCK_ITEM, 90, 1, 2),
    entry("base:cinder_leather", 210, 2, 6),
    entry("base:saddle", 190, 1, 1),
    entry("base:soul_sand", 190, 4, 9),
    entry(UPGRADE_TEMPLATE_ITEM, 100, 1, 1),
];

const BASTION_HOUSING_ENTRIES: [LootEntry; 6] = [
    entry("base:gold_ingot", 240, 2, 6),
    entry(GOLD_BLOCK_ITEM, 110, 1, 2),
    entry("base:iron_ingot", 180, 2, 5),
    entry("base:spectral_arrow", 190, 4, 10),
    entry("base:crying_obsidian", 170, 1, 4),
    entry(UPGRADE_TEMPLATE_ITEM, 110, 1, 1),
];

const BASTION_TREASURY_ENTRIES: [LootEntry; 6] = [
    entry(GOLD_BLOCK_ITEM, 260, 2, 5),
    entry("base:gold_ingot", 210, 4, 10),
    entry(ANCIENT_DEBRIS_ITEM, 90, 1, 2),
    entry("base:crying_obsidian", 140, 2, 5),
    entry("base:amber_gem", 100, 1, 3),
    entry(UPGRADE_TEMPLATE_ITEM, 200, 1, 2),
];

pub const CITADEL_BREW_CHEST_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:citadel_brew_chest",
    rolls_min: 3,
    rolls_max: 5,
    entries: &CITADEL_BREW_ENTRIES,
};

pub const CITADEL_GOLD_CHEST_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:citadel_gold_chest",
    rolls_min: 3,
    rolls_max: 5,
    entries: &CITADEL_GOLD_ENTRIES,
};

pub const BASTION_BRIDGE_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:bastion_bridge",
    rolls_min: 3,
    rolls_max: 5,
    entries: &BASTION_BRIDGE_ENTRIES,
};

pub const BASTION_STABLES_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:bastion_stables",
    rolls_min: 3,
    rolls_max: 5,
    entries: &BASTION_STABLES_ENTRIES,
};

pub const BASTION_HOUSING_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:bastion_housing",
    rolls_min: 3,
    rolls_max: 5,
    entries: &BASTION_HOUSING_ENTRIES,
};

pub const BASTION_TREASURY_LOOT: WeightedLootTable = WeightedLootTable {
    id: "cinder:bastion_treasury",
    rolls_min: 4,
    rolls_max: 6,
    entries: &BASTION_TREASURY_ENTRIES,
};

pub const ALL_CINDER_LOOT_TABLES: [&WeightedLootTable; 6] = [
    &CITADEL_BREW_CHEST_LOOT,
    &CITADEL_GOLD_CHEST_LOOT,
    &BASTION_BRIDGE_LOOT,
    &BASTION_STABLES_LOOT,
    &BASTION_HOUSING_LOOT,
    &BASTION_TREASURY_LOOT,
];

pub fn citadel_loot_table(gold_chest: bool) -> &'static WeightedLootTable {
    if gold_chest {
        &CITADEL_GOLD_CHEST_LOOT
    } else {
        &CITADEL_BREW_CHEST_LOOT
    }
}

pub fn bastion_loot_table(layout: BastionLayout) -> &'static WeightedLootTable {
    match layout {
        BastionLayout::Bridge => &BASTION_BRIDGE_LOOT,
        BastionLayout::Stables => &BASTION_STABLES_LOOT,
        BastionLayout::Housing => &BASTION_HOUSING_LOOT,
        BastionLayout::Treasury => &BASTION_TREASURY_LOOT,
    }
}

pub fn cinder_loot_table(
    kind: CinderSiteKind,
    layout: Option<BastionLayout>,
    gold_chest: bool,
) -> &'static WeightedLootTable {
    match kind {
        CinderSiteKind::Citadel => citadel_loot_table(gold_chest),
        CinderSiteKind::Bastion => bastion_loot_table(layout.unwrap_or(BastionLayout::Bridge)),
    }
}

pub fn upgrade_template_chance_bps(table: &WeightedLootTable) -> u32 {
    table.item_chance_bps(UPGRADE_TEMPLATE_ITEM)
}

pub fn roll_cinder_site_loot(
    anchor: &CinderSiteAnchor,
    r: &dyn Rolls,
    container_index: u32,
    gold_chest: bool,
) -> Vec<LootStack> {
    let table = cinder_loot_table(anchor.kind, anchor.bastion_layout, gold_chest);
    let mode_tag = match (anchor.kind, anchor.bastion_layout, gold_chest) {
        (CinderSiteKind::Citadel, _, false) => 0_u32,
        (CinderSiteKind::Citadel, _, true) => 1_u32,
        (CinderSiteKind::Bastion, Some(l), _) => 2 + l as u32,
        (CinderSiteKind::Bastion, None, _) => 2_u32,
    };
    let salt = anchor.kind.salt() ^ 0x00C1_0000 ^ (mode_tag << 8);
    roll_weighted_table(
        table,
        r,
        salt,
        anchor.site_key as i64,
        i64::from(container_index),
        i64::from(mode_tag),
    )
}

/// 远古残骸深层分布高度带。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebrisBand {
    pub min_y: Coord,
    pub max_y: Coord,
    pub weight: u32,
    pub vein_min: u32,
    pub vein_max: u32,
}

/// 深层峰值集中于 Y=8..=22，中层与高层呈递减分布。
pub const ANCIENT_DEBRIS_BANDS: [DebrisBand; 3] = [
    DebrisBand {
        min_y: 8,
        max_y: 22,
        weight: 600,
        vein_min: 1,
        vein_max: 3,
    },
    DebrisBand {
        min_y: 23,
        max_y: 64,
        weight: 280,
        vein_min: 1,
        vein_max: 2,
    },
    DebrisBand {
        min_y: 65,
        max_y: 119,
        weight: 120,
        vein_min: 1,
        vein_max: 1,
    },
];

pub fn debris_weight_at_y(y: Coord) -> u32 {
    ANCIENT_DEBRIS_BANDS
        .into_iter()
        .find(|b| (b.min_y..=b.max_y).contains(&y))
        .map_or(0, |b| b.weight)
}

/// 在给定 16x16 区块 `(cx, cz)` 中按深度权重确定性抽取一处远古残骸矿脉位置与规模。
pub fn roll_debris_vein(
    r: &dyn Rolls,
    cx: Coord,
    cz: Coord,
    attempt: u32,
) -> Option<(BlockPos, u32)> {
    let total: u32 = ANCIENT_DEBRIS_BANDS.iter().map(|b| b.weight).sum();
    if total == 0 {
        return None;
    }
    let salt = 0x4445_4252_u32.wrapping_add(attempt.saturating_mul(8));
    let mut cursor = u32::from(r.roll(salt, cx, i64::from(attempt), cz)) % total;
    let mut band = ANCIENT_DEBRIS_BANDS[0];
    for candidate in ANCIENT_DEBRIS_BANDS {
        if cursor < candidate.weight {
            band = candidate;
            break;
        }
        cursor -= candidate.weight;
    }
    let span_y = band.max_y.checked_sub(band.min_y)?.checked_add(1)?;
    let y = band
        .min_y
        .checked_add(i64::from(r.roll(salt + 1, cx, i64::from(attempt), cz)) % span_y)?;
    let x = cx
        .checked_mul(16)?
        .checked_add(i64::from(r.roll(salt + 2, cx, y, cz)) % 16)?;
    let z = cz
        .checked_mul(16)?
        .checked_add(i64::from(r.roll(salt + 3, cx, y, cz)) % 16)?;
    let vein_span = band.vein_max.saturating_sub(band.vein_min) + 1;
    let size = band.vein_min + u32::from(r.roll(salt + 4, cx, y, cz)) % vein_span;
    Some((BlockPos::new(x, y, z), size))
}

/// 校验全部 6 张炽隙战利品表与远古残骸高度带契约。
pub fn validate_cinder_tables() -> Vec<&'static str> {
    let mut errors = vec![];
    for table in ALL_CINDER_LOOT_TABLES {
        if table.entries.is_empty() || table.total_weight() == 0 {
            errors.push("cinder loot table has no weighted entries");
        }
        if table.rolls_min == 0 || table.rolls_min > table.rolls_max {
            errors.push("cinder loot table roll range invalid");
        }
        if table
            .entries
            .iter()
            .any(|e| e.weight == 0 || e.min_count == 0 || e.min_count > e.max_count)
        {
            errors.push("cinder loot table entry invalid");
        }
    }
    if upgrade_template_chance_bps(&BASTION_TREASURY_LOOT)
        <= upgrade_template_chance_bps(&BASTION_BRIDGE_LOOT)
    {
        errors.push("treasury must exceed bridge upgrade template chance");
    }
    if debris_weight_at_y(15) <= debris_weight_at_y(90) {
        errors.push("ancient debris must peak at deep layer");
    }
    errors
}
