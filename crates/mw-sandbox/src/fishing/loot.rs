//! 分层钓鱼战利品表与开放水域（5×4×5 露天）判定。
//! 纯整数权重，确定性随机数由调用方传入，单机与服务端严格一致。

use mw_world::BlockPos;

/// 开放水域水平半径（`2` 对应 `5×5` 面积）。
pub const OPEN_WATER_RADIUS: i64 = 2;
/// 开放水域需要连续深水的层数（含水面共 2 层水，其上 2 层露天空气，总高 4 层）。
pub const OPEN_WATER_DEPTH: i64 = 2;

/// 战利品三大分层。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootTier {
    /// 渔获（4 种鱼）。
    Fish,
    /// 开放水域宝藏（仅 5×4×5 露天水域可达）。
    Treasure,
    /// 杂物（7 种）。
    Junk,
}

/// 分层权重（非负整数）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierWeights {
    /// 渔获权重。
    pub fish: u32,
    /// 宝藏权重（非开放水域恒为 0）。
    pub treasure: u32,
    /// 杂物权重。
    pub junk: u32,
}

impl TierWeights {
    /// 总权重。
    pub const fn total(self) -> u32 {
        self.fish + self.treasure + self.junk
    }
}

/// 一次确定的钓鱼结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatchRoll {
    /// 所属层级。
    pub tier: LootTier,
    /// 稳定物品键（纯底座可用）。
    pub item: &'static str,
    /// 附加的铭刻词条 `(id, level)`，仅宝藏卷轴/弓/钓竿带词条。
    pub enchant: Option<(&'static str, u8)>,
}

/// 4 种渔获与相对权重。
pub const FISH_TABLE: &[(&str, u32)] = &[
    ("raw_fish", 60),
    ("raw_salmon", 25),
    ("pufferfish", 13),
    ("tropical_fish", 2),
];

/// 开放水域宝藏表（6 类等权，其中卷轴/弓/钓竿附带随机词条）。
pub const TREASURE_TABLE: &[&str] = &[
    "inscribed_scroll",
    "bow",
    "fishing_rod",
    "name_tag",
    "saddle",
    "nautilus_shell",
];

/// 7 种杂物与相对权重。
pub const JUNK_TABLE: &[(&str, u32)] = &[
    ("leather", 10),
    ("bowl", 10),
    ("stick", 5),
    ("ink_sac", 1),
    ("bone", 10),
    ("tripwire_hook", 10),
    ("water_bottle", 10),
];

const SCROLL_ENCHANTS: &[(&str, u8)] = &[
    ("angler_lure", 2),
    ("tide_luck", 2),
    ("quick_hand", 2),
    ("unbreaking", 2),
    ("far_volley", 1),
    ("feather_drop", 2),
];
const BOW_ENCHANTS: &[(&str, u8)] = &[("far_volley", 2), ("keen_pierce", 1), ("unbreaking", 2)];
const ROD_ENCHANTS: &[(&str, u8)] = &[
    ("angler_lure", 2),
    ("tide_luck", 2),
    ("unbreaking", 2),
    ("angler_lure", 3),
    ("tide_luck", 3),
];

fn is_water_name(name: Option<&str>) -> bool {
    name.is_some_and(|n| n == "base:water" || n.starts_with("base:water:"))
}

fn is_clear_air(name: Option<&str>) -> bool {
    name.is_none_or(|n| n == "base:air" || n == "air")
}

/// 判定水面格 `origin` 是否属于露天开放水域（5×4×5）：
/// - `dx ∈ -2..=2, dz ∈ -2..=2` 的 5×5 区域内；
/// - `dy ∈ -1..=0`（水面与水下一格）全为水；
/// - `dy ∈ 1..=2`（水面上两格）全为空气，且 `has_sky(x, z, origin.y + 3)` 为真。
pub fn is_open_water<'a>(
    origin: BlockPos,
    get_block: impl Fn(BlockPos) -> Option<&'a str>,
    has_sky: impl Fn(i64, i64, i64) -> bool,
) -> bool {
    for dx in -OPEN_WATER_RADIUS..=OPEN_WATER_RADIUS {
        for dz in -OPEN_WATER_RADIUS..=OPEN_WATER_RADIUS {
            let x = origin.x.saturating_add(dx);
            let z = origin.z.saturating_add(dz);
            for dy in (1 - OPEN_WATER_DEPTH)..=0 {
                let p = BlockPos::new(x, origin.y.saturating_add(dy), z);
                if !is_water_name(get_block(p)) {
                    return false;
                }
            }
            for dy in 1..=2 {
                let p = BlockPos::new(x, origin.y.saturating_add(dy), z);
                if !is_clear_air(get_block(p)) {
                    return false;
                }
            }
            if !has_sky(x, z, origin.y.saturating_add(3)) {
                return false;
            }
        }
    }
    true
}

/// 计算当前是否开放水域与海之眷顾等级（0..=3）对应的三大分层权重。
pub fn tier_weights(open_water: bool, luck_level: u8) -> TierWeights {
    let luck = u32::from(luck_level.min(3));
    let fish = 850u32.saturating_sub(luck * 20).max(600);
    let junk = 100u32.saturating_sub(luck * 25).max(20);
    let treasure = if open_water { 50 + luck * 30 } else { 0 };
    TierWeights {
        fish,
        treasure,
        junk,
    }
}

fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn pick_weighted<'a>(table: &[(&'a str, u32)], roll: u64) -> &'a str {
    let total: u32 = table.iter().map(|&(_, w)| w).sum();
    let mut pick = (roll % u64::from(total.max(1))) as u32;
    for &(item, w) in table {
        if pick < w {
            return item;
        }
        pick -= w;
    }
    table[0].0
}

/// 根据确定性种子 `roll`、是否开放水域与海之眷顾等级抽取一件战利品。
pub fn roll_catch(roll: u64, open_water: bool, luck_level: u8) -> CatchRoll {
    let w = tier_weights(open_water, luck_level);
    let t = (mix64(roll) % u64::from(w.total())) as u32;
    let sub = mix64(roll ^ 0xF15C_A7C4_0000_0001);
    let ench_roll = mix64(roll ^ 0xE4C4_4001_0000_0002);
    if t < w.treasure {
        let item = TREASURE_TABLE[(sub as usize) % TREASURE_TABLE.len()];
        let enchant = match item {
            "inscribed_scroll" => {
                Some(SCROLL_ENCHANTS[(ench_roll as usize) % SCROLL_ENCHANTS.len()])
            }
            "bow" => Some(BOW_ENCHANTS[(ench_roll as usize) % BOW_ENCHANTS.len()]),
            "fishing_rod" => Some(ROD_ENCHANTS[(ench_roll as usize) % ROD_ENCHANTS.len()]),
            _ => None,
        };
        CatchRoll {
            tier: LootTier::Treasure,
            item,
            enchant,
        }
    } else if t < w.treasure + w.junk {
        CatchRoll {
            tier: LootTier::Junk,
            item: pick_weighted(JUNK_TABLE, sub),
            enchant: None,
        }
    } else {
        CatchRoll {
            tier: LootTier::Fish,
            item: pick_weighted(FISH_TABLE, sub),
            enchant: None,
        }
    }
}
