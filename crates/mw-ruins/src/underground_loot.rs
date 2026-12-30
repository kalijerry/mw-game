//! 四类地下/考古遗迹的确定性加权战利品表与试炼宝库掉率定义。
//!
//! 区分普通试炼宝库与不祥试炼宝库的奖励池及重锤核心掉率；
//! 所有抽取仅依赖 [`Rolls`] 与显式种子键，不含墙钟或全局随机流。

use crate::loot::LootStack;
use crate::trial_spawner::TrialTier;
use crate::underground_sites::{UndergroundSiteAnchor, UndergroundSiteKind};
use crate::Rolls;

/// 试炼不祥宝库稀世核心组件 ID。
pub const HEAVY_CORE_ITEM: &str = "base:heavy_core";

/// 加权战利品表中的单个条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootEntry {
    /// 物品 ID。
    pub item: &'static str,
    /// 抽取权重。
    pub weight: u32,
    /// 单次命中最小数量。
    pub min_count: u32,
    /// 单次命中最大数量。
    pub max_count: u32,
}

const fn entry(item: &'static str, weight: u32, min_count: u32, max_count: u32) -> LootEntry {
    LootEntry {
        item,
        weight,
        min_count,
        max_count,
    }
}

/// 确定性加权战利品表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeightedLootTable {
    /// 战利品表稳定标识 ID。
    pub id: &'static str,
    /// 最小抽取次数。
    pub rolls_min: u32,
    /// 最大抽取次数。
    pub rolls_max: u32,
    /// 候选加权条目列表。
    pub entries: &'static [LootEntry],
}

impl WeightedLootTable {
    /// 返回表内全部条目权重之和。
    pub fn total_weight(&self) -> u64 {
        self.entries.iter().map(|e| u64::from(e.weight)).sum()
    }

    /// 按条目 ID 返回单次抽取的概率万分比（整数 bps）。
    pub fn item_chance_bps(&self, item: &str) -> u32 {
        let total = self.total_weight();
        if total == 0 {
            return 0;
        }
        let weight: u64 = self
            .entries
            .iter()
            .filter(|e| e.item == item)
            .map(|e| u64::from(e.weight))
            .sum();
        ((weight.saturating_mul(10_000)) / total) as u32
    }
}

const MINESHAFT_ENTRIES: [LootEntry; 8] = [
    entry("base:rail", 220, 4, 8),
    entry("base:torch", 200, 4, 12),
    entry("base:coal", 160, 3, 8),
    entry("base:iron_ingot", 140, 1, 4),
    entry("base:copper_ingot", 120, 2, 6),
    entry("base:bread", 90, 1, 3),
    entry("base:gold_nugget", 50, 2, 6),
    entry("base:amber_gem", 20, 1, 2),
];

const DUNGEON_ENTRIES: [LootEntry; 7] = [
    entry("base:iron_ingot", 200, 1, 4),
    entry("base:string", 200, 2, 5),
    entry("base:bone", 180, 2, 6),
    entry("base:wheat", 160, 2, 5),
    entry("base:coal", 140, 2, 6),
    entry("base:cobalt_gem", 70, 1, 2),
    entry("base:echo_disc", 50, 1, 1),
];

const TRIAL_STANDARD_ENTRIES: [LootEntry; 6] = [
    entry("base:copper_ingot", 260, 4, 10),
    entry("base:arrow", 220, 4, 12),
    entry("base:gust_orb", 180, 2, 6),
    entry("base:emerald_gem", 160, 2, 4),
    entry("base:iron_ingot", 120, 2, 5),
    entry("base:vault_trim", 60, 1, 1),
];

const TRIAL_OMINOUS_ENTRIES: [LootEntry; 6] = [
    entry("base:emerald_gem", 240, 4, 10),
    entry("base:gust_orb", 220, 4, 8),
    entry("base:cobalt_gem", 215, 2, 4),
    entry("base:vault_trim", 150, 1, 1),
    entry("base:relic_disc", 100, 1, 1),
    entry(HEAVY_CORE_ITEM, 75, 1, 1),
];

const ANCIENT_ROAD_ENTRIES: [LootEntry; 6] = [
    entry("base:arch_sherd", 260, 1, 2),
    entry("base:hearth_sherd", 220, 1, 2),
    entry("base:copper_ingot", 180, 2, 5),
    entry("base:jade_gem", 160, 1, 2),
    entry("base:grove_trim", 110, 1, 1),
    entry("base:relic_disc", 70, 1, 1),
];

/// 废弃矿井矿车宝箱战利品表。
pub const MINESHAFT_LOOT: WeightedLootTable = WeightedLootTable {
    id: "underground:mineshaft_cart_chest",
    rolls_min: 3,
    rolls_max: 5,
    entries: &MINESHAFT_ENTRIES,
};

/// 地牢宝箱战利品表。
pub const DUNGEON_LOOT: WeightedLootTable = WeightedLootTable {
    id: "underground:dungeon_chest",
    rolls_min: 3,
    rolls_max: 5,
    entries: &DUNGEON_ENTRIES,
};

/// 普通试炼宝库战利品表。
pub const TRIAL_VAULT_STANDARD_LOOT: WeightedLootTable = WeightedLootTable {
    id: "underground:trial_vault_standard",
    rolls_min: 2,
    rolls_max: 4,
    entries: &TRIAL_STANDARD_ENTRIES,
};

/// 不祥试炼宝库战利品表（含重锤核心掉落）。
pub const TRIAL_VAULT_OMINOUS_LOOT: WeightedLootTable = WeightedLootTable {
    id: "underground:trial_vault_ominous",
    rolls_min: 3,
    rolls_max: 5,
    entries: &TRIAL_OMINOUS_ENTRIES,
};

/// 古道遗址储藏战利品表。
pub const ANCIENT_ROAD_LOOT: WeightedLootTable = WeightedLootTable {
    id: "underground:ancient_road_cache",
    rolls_min: 2,
    rolls_max: 4,
    entries: &ANCIENT_ROAD_ENTRIES,
};

/// 获取指定地下遗迹与试炼等级对应的战利品表。
pub fn underground_loot_table(
    kind: UndergroundSiteKind,
    tier: TrialTier,
) -> &'static WeightedLootTable {
    match kind {
        UndergroundSiteKind::Mineshaft => &MINESHAFT_LOOT,
        UndergroundSiteKind::Dungeon => &DUNGEON_LOOT,
        UndergroundSiteKind::TrialChamber => match tier {
            TrialTier::Standard => &TRIAL_VAULT_STANDARD_LOOT,
            TrialTier::Ominous => &TRIAL_VAULT_OMINOUS_LOOT,
        },
        UndergroundSiteKind::AncientRoadRuins => &ANCIENT_ROAD_LOOT,
    }
}

/// 返回某战利品表单次抽取产出重锤核心（`base:heavy_core`）的概率万分比。
pub fn heavy_core_chance_bps(table: &WeightedLootTable) -> u32 {
    table.item_chance_bps(HEAVY_CORE_ITEM)
}

fn merge_stack(stacks: &mut Vec<LootStack>, item: &'static str, count: u32) {
    if count == 0 {
        return;
    }
    if let Some(existing) = stacks.iter_mut().find(|s| s.item == item) {
        existing.count = existing.count.saturating_add(count);
    } else {
        stacks.push(LootStack { item, count });
    }
}

/// 使用确定性 [`Rolls`] 对加权战利品表执行一次完整抽取，相同物品按首次出现顺序合并。
pub fn roll_weighted_table(
    table: &WeightedLootTable,
    r: &dyn Rolls,
    salt: u32,
    key_a: i64,
    key_b: i64,
    key_c: i64,
) -> Vec<LootStack> {
    let total = table.total_weight();
    if total == 0 || table.entries.is_empty() || table.rolls_min > table.rolls_max {
        return vec![];
    }
    let roll_span = table.rolls_max - table.rolls_min + 1;
    let draw_count = table.rolls_min + u32::from(r.roll(salt, key_a, key_b, key_c)) % roll_span;
    let mut stacks = vec![];
    for idx in 0..draw_count {
        let pick_salt = salt.wrapping_add(idx.saturating_mul(2) + 1);
        let qty_salt = pick_salt.wrapping_add(1);
        let mut cursor = u64::from(r.roll(pick_salt, key_a, key_b, key_c)) % total;
        let mut chosen = table.entries[0];
        for &e in table.entries {
            let w = u64::from(e.weight);
            if cursor < w {
                chosen = e;
                break;
            }
            cursor -= w;
        }
        let qty_span = chosen.max_count.saturating_sub(chosen.min_count) + 1;
        let count = chosen.min_count + u32::from(r.roll(qty_salt, key_a, key_b, key_c)) % qty_span;
        merge_stack(&mut stacks, chosen.item, count);
    }
    stacks
}

/// 基于遗迹锚点、容器序号与试炼等级执行确定性战利品抽取。
pub fn roll_site_loot(
    anchor: &UndergroundSiteAnchor,
    r: &dyn Rolls,
    container_index: u32,
    tier: TrialTier,
) -> Vec<LootStack> {
    let table = underground_loot_table(anchor.kind, tier);
    let tier_tag = match tier {
        TrialTier::Standard => 0,
        TrialTier::Ominous => 1,
    };
    let salt = anchor.kind.salt() ^ 0x00A5_0000 ^ (tier_tag << 8);
    roll_weighted_table(
        table,
        r,
        salt,
        anchor.site_key as i64,
        i64::from(container_index),
        i64::from(tier_tag),
    )
}

/// 校验全部 5 张地下/考古战利品表的结构完整性与试炼重锤核心掉率契约。
pub fn validate_underground_tables() -> Vec<&'static str> {
    let mut errors = vec![];
    let tables = [
        &MINESHAFT_LOOT,
        &DUNGEON_LOOT,
        &TRIAL_VAULT_STANDARD_LOOT,
        &TRIAL_VAULT_OMINOUS_LOOT,
        &ANCIENT_ROAD_LOOT,
    ];
    for table in tables {
        if table.entries.is_empty() || table.total_weight() == 0 {
            errors.push("loot table has no weighted entries");
        }
        if table.rolls_min == 0 || table.rolls_min > table.rolls_max {
            errors.push("loot table roll range invalid");
        }
        if table
            .entries
            .iter()
            .any(|e| e.weight == 0 || e.min_count == 0 || e.min_count > e.max_count)
        {
            errors.push("loot table entry invalid");
        }
    }
    if heavy_core_chance_bps(&TRIAL_VAULT_STANDARD_LOOT) != 0 {
        errors.push("standard trial vault must not drop heavy core");
    }
    if heavy_core_chance_bps(&TRIAL_VAULT_OMINOUS_LOOT) == 0 {
        errors.push("ominous trial vault must drop heavy core");
    }
    errors
}
