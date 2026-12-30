//! 终境城高塔、浮空帆舰与外岛折跃果林的战利品权重表与固定产出确定性抽取。
//! 所有抽取仅依赖 [`Rolls`] 与显式键，无墙钟、无共享随机流。

use crate::loot::LootStack;
use crate::underground_loot::{roll_weighted_table, LootEntry, WeightedLootTable};
use crate::void_sites::{VoidSiteAnchor, VoidSiteKind};
use crate::Rolls;

/// 浮空帆舰固定产出：气动滑翔翼。
pub const AERO_GLIDER_ITEM: &str = "base:aero_glider";
/// 浮空帆舰固定产出：界核守卫首领头颅。
pub const WARDEN_TROPHY_HEAD_ITEM: &str = "base:warden_trophy_head";
/// 终境酿造原料：滞留虚空吐息。
pub const VOID_LINGERING_MIST_ITEM: &str = "base:void_lingering_mist";
/// 壳塔炮台怪掉落：便携折叠储物箱外壳。
pub const FOLD_SHELL_ITEM: &str = "base:fold_shell";
/// 外岛折跃果树产出：折跃果。
pub const WARP_FRUIT_ITEM: &str = "base:warp_fruit";

/// 终境高阶铭刻装备池。
pub const INSCRIBED_GEAR_ITEMS: [&str; 7] = [
    "base:inscribed_blade",
    "base:inscribed_pickaxe",
    "base:inscribed_helm",
    "base:inscribed_cuirass",
    "base:inscribed_greaves",
    "base:inscribed_boots",
    "base:inscribed_bow",
];

/// 浮空帆舰船舱固定奖励（不随箱子随机波动，首刷归属后由存档幂等保护）。
pub const SKY_SHIP_FIXED_REWARDS: [LootStack; 3] = [
    LootStack {
        item: AERO_GLIDER_ITEM,
        count: 1,
    },
    LootStack {
        item: WARDEN_TROPHY_HEAD_ITEM,
        count: 1,
    },
    LootStack {
        item: VOID_LINGERING_MIST_ITEM,
        count: 2,
    },
];

/// 获取浮空帆舰船舱固定产出清单。
pub const fn sky_ship_fixed_rewards() -> &'static [LootStack] {
    &SKY_SHIP_FIXED_REWARDS
}

const fn entry(item: &'static str, weight: u32, min_count: u32, max_count: u32) -> LootEntry {
    LootEntry {
        item,
        weight,
        min_count,
        max_count,
    }
}

const WARP_GROVE_ENTRIES: [LootEntry; 5] = [
    entry(WARP_FRUIT_ITEM, 360, 2, 6),
    entry("base:void_quartz", 240, 2, 5),
    entry("base:void_lamp", 160, 1, 3),
    entry("base:amber_gem", 140, 1, 2),
    entry(VOID_LINGERING_MIST_ITEM, 100, 1, 1),
];

const VOID_CITY_TOWER_ENTRIES: [LootEntry; 12] = [
    entry("base:gold_ingot", 170, 2, 7),
    entry("base:iron_ingot", 150, 3, 8),
    entry("base:emerald_gem", 120, 1, 4),
    entry("base:cobalt_gem", 100, 1, 3),
    entry(FOLD_SHELL_ITEM, 110, 1, 2),
    entry("base:inscribed_blade", 60, 1, 1),
    entry("base:inscribed_pickaxe", 60, 1, 1),
    entry("base:inscribed_helm", 45, 1, 1),
    entry("base:inscribed_cuirass", 45, 1, 1),
    entry("base:inscribed_greaves", 45, 1, 1),
    entry("base:inscribed_boots", 45, 1, 1),
    entry("base:inscribed_bow", 50, 1, 1),
];

const SKY_SHIP_CHEST_ENTRIES: [LootEntry; 12] = [
    entry("base:cobalt_gem", 110, 2, 4),
    entry("base:emerald_gem", 110, 2, 5),
    entry(FOLD_SHELL_ITEM, 130, 1, 2),
    entry(VOID_LINGERING_MIST_ITEM, 100, 1, 3),
    entry("base:gold_ingot", 90, 3, 8),
    entry("base:inscribed_blade", 75, 1, 1),
    entry("base:inscribed_pickaxe", 75, 1, 1),
    entry("base:inscribed_helm", 60, 1, 1),
    entry("base:inscribed_cuirass", 65, 1, 1),
    entry("base:inscribed_greaves", 60, 1, 1),
    entry("base:inscribed_boots", 60, 1, 1),
    entry("base:inscribed_bow", 65, 1, 1),
];

/// 折跃果林储藏箱战利品表。
pub const WARP_GROVE_CACHE_LOOT: WeightedLootTable = WeightedLootTable {
    id: "void:warp_grove_cache",
    rolls_min: 2,
    rolls_max: 4,
    entries: &WARP_GROVE_ENTRIES,
};

/// 终境城高塔宝箱战利品表。
pub const VOID_CITY_TOWER_LOOT: WeightedLootTable = WeightedLootTable {
    id: "void:void_city_tower",
    rolls_min: 3,
    rolls_max: 6,
    entries: &VOID_CITY_TOWER_ENTRIES,
};

/// 浮空帆舰船舱宝藏箱战利品表。
pub const SKY_SHIP_CHEST_LOOT: WeightedLootTable = WeightedLootTable {
    id: "void:sky_ship_chest",
    rolls_min: 4,
    rolls_max: 6,
    entries: &SKY_SHIP_CHEST_ENTRIES,
};

/// 全部 3 张终境战利品表集合。
pub const ALL_VOID_LOOT_TABLES: [&WeightedLootTable; 3] = [
    &WARP_GROVE_CACHE_LOOT,
    &VOID_CITY_TOWER_LOOT,
    &SKY_SHIP_CHEST_LOOT,
];

/// 按终境结构类型返回对应箱子战利品表。
pub const fn void_loot_table(kind: VoidSiteKind) -> &'static WeightedLootTable {
    match kind {
        VoidSiteKind::WarpGrove => &WARP_GROVE_CACHE_LOOT,
        VoidSiteKind::VoidCity => &VOID_CITY_TOWER_LOOT,
        VoidSiteKind::SkyShip => &SKY_SHIP_CHEST_LOOT,
    }
}

/// 统计指定战利品表单次抽取命中任意高阶铭刻装备的概率万分比（整数 bps）。
pub fn inscribed_gear_chance_bps(table: &WeightedLootTable) -> u32 {
    INSCRIBED_GEAR_ITEMS
        .iter()
        .map(|item| table.item_chance_bps(item))
        .sum()
}

/// 浮空帆舰船舱完整结算：固定奖励 + 船舱宝藏箱加权抽取。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkyShipCabinLoot {
    /// 船舱固定产出清单。
    pub fixed: Vec<LootStack>,
    /// 船舱宝藏箱随机抽取结果。
    pub chest: Vec<LootStack>,
}

/// 对终境结构容器确定性抽取战利品。
pub fn roll_void_site_loot(
    anchor: &VoidSiteAnchor,
    r: &dyn Rolls,
    container_index: u32,
) -> Vec<LootStack> {
    let table = void_loot_table(anchor.kind);
    let mode_tag = anchor.kind as u32;
    let salt = anchor.kind.salt() ^ 0x00D1_0000 ^ (mode_tag << 8);
    roll_weighted_table(
        table,
        r,
        salt,
        anchor.site_key as i64,
        i64::from(container_index),
        i64::from(mode_tag),
    )
}

/// 对浮空帆舰船舱确定性结算固定产出（滑翔翼、首领头颅、滞留虚空吐息）与箱内加权奖励。
pub fn roll_sky_ship_cabin(
    anchor: &VoidSiteAnchor,
    r: &dyn Rolls,
    container_index: u32,
) -> SkyShipCabinLoot {
    let salt = VoidSiteKind::SkyShip.salt() ^ 0x00D2_0000;
    let chest = roll_weighted_table(
        &SKY_SHIP_CHEST_LOOT,
        r,
        salt,
        anchor.site_key as i64,
        i64::from(container_index),
        i64::from(VoidSiteKind::SkyShip as u32),
    );
    SkyShipCabinLoot {
        fixed: SKY_SHIP_FIXED_REWARDS.to_vec(),
        chest,
    }
}

/// 校验全部 3 张终境战利品表与固定产出契约。
pub fn validate_void_tables() -> Vec<&'static str> {
    let mut errors = vec![];
    for table in ALL_VOID_LOOT_TABLES {
        if table.entries.is_empty() || table.total_weight() == 0 {
            errors.push("void loot table has no weighted entries");
        }
        if table.rolls_min == 0 || table.rolls_min > table.rolls_max {
            errors.push("void loot table roll range invalid");
        }
        if table
            .entries
            .iter()
            .any(|e| e.weight == 0 || e.min_count == 0 || e.min_count > e.max_count)
        {
            errors.push("void loot table entry invalid");
        }
    }
    if !SKY_SHIP_FIXED_REWARDS
        .iter()
        .any(|s| s.item == AERO_GLIDER_ITEM && s.count >= 1)
    {
        errors.push("sky ship must guarantee aero glider");
    }
    if !SKY_SHIP_FIXED_REWARDS
        .iter()
        .any(|s| s.item == WARDEN_TROPHY_HEAD_ITEM && s.count >= 1)
    {
        errors.push("sky ship must guarantee warden trophy head");
    }
    if inscribed_gear_chance_bps(&SKY_SHIP_CHEST_LOOT)
        <= inscribed_gear_chance_bps(&VOID_CITY_TOWER_LOOT)
    {
        errors.push("sky ship chest must exceed void city tower inscribed gear chance");
    }
    if inscribed_gear_chance_bps(&WARP_GROVE_CACHE_LOOT) != 0 {
        errors.push("warp grove cache must not drop inscribed gear");
    }
    errors
}
