//! 纯底座夜间敌怪与被动动物生态最小规则（近战/远程/爆裂与繁殖）。
//! 坐标固定 64 位 [`Coord`]，时间用整数毫秒，无可选特性或浮点随机依赖。

use mw_world::Coord;

/// 敌怪自然刷新允许的最高天空光（纯底座契约要求光照 0 且非和平难度）。
pub const DEFAULT_MAX_SPAWN_SKY_LIGHT: u8 = 0;
/// 敌怪自然刷新允许的最高方块光（纯底座契约要求光照 0 且非和平难度）。
pub const DEFAULT_MAX_SPAWN_BLOCK_LIGHT: u8 = 0;
/// 万分比满概率基数（100%）。
pub const CHANCE_BPS_FULL: u16 = 10_000;

/// 单条确定性掉落规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropRule {
    /// 掉落物稳定键名。
    pub item: &'static str,
    /// 最少掉落数量。
    pub min_count: u16,
    /// 最多掉落数量。
    pub max_count: u16,
    /// 触发概率（万分比，0..=10000）。
    pub chance_bps: u16,
}

/// 掉落结算结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RolledDrop {
    /// 掉落物稳定键名。
    pub item: &'static str,
    /// 实际掉落数量。
    pub count: u16,
}

/// 夜间敌怪攻击模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightMobAttack {
    /// 近战贴身攻击。
    Melee,
    /// 远程投射攻击。
    Ranged {
        /// 投射物速度（毫米/秒）。
        projectile_speed_mm_s: u32,
    },
    /// 蓄力爆裂攻击。
    Burst {
        /// 爆裂半径（毫米）。
        blast_radius_mm: u32,
        /// 引信时长（毫秒）。
        fuse_ms: u64,
    },
}

/// 夜间敌怪静态规格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightMobSpec {
    /// 稳定生物种类键名。
    pub kind: &'static str,
    /// 最大生命值。
    pub max_hp: u32,
    /// 移动速度（毫米/秒）。
    pub speed_mm_s: u32,
    /// 攻击触发距离（毫米）。
    pub attack_range_mm: u32,
    /// 单次基础伤害。
    pub damage: u32,
    /// 攻击方式。
    pub attack: NightMobAttack,
    /// 允许刷新的最高天空光。
    pub max_sky_light: u8,
    /// 允许刷新的最高方块光。
    pub max_block_light: u8,
    /// 掉落规则表。
    pub drops: &'static [DropRule],
}

/// 被动动物静态规格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveAnimalSpec {
    /// 稳定生物种类键名。
    pub kind: &'static str,
    /// 最大生命值。
    pub max_hp: u32,
    /// 移动速度（毫米/秒）。
    pub speed_mm_s: u32,
    /// 引诱与繁殖物品键名列表。
    pub attract_items: &'static [&'static str],
    /// 繁殖冷却（毫秒）。
    pub breed_cooldown_ms: u64,
    /// 幼体成长时长（毫秒）。
    pub growth_ms: u64,
    /// 掉落规则表。
    pub drops: &'static [DropRule],
}

#[rustfmt::skip]
const fn d(item: &'static str, min_count: u16, max_count: u16, chance_bps: u16) -> DropRule {
    DropRule { item, min_count, max_count, chance_bps }
}

/// 纯底座 3 类夜间敌怪：暗夜行者（近战）、枯骨射手（远程）、爆裂萤体（爆裂）。
#[rustfmt::skip]
pub const NIGHT_MOBS: [NightMobSpec; 3] = [
    NightMobSpec { kind: "base:night_stalker", max_hp: 20, speed_mm_s: 2_800, attack_range_mm: 1_500, damage: 4, attack: NightMobAttack::Melee,
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:bone", 1, 2, 8_500), d("base:fiber", 1, 2, 6_000)] },
    NightMobSpec { kind: "base:bone_archer", max_hp: 16, speed_mm_s: 2_400, attack_range_mm: 14_000, damage: 3, attack: NightMobAttack::Ranged { projectile_speed_mm_s: 24_000 },
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:bone", 1, 2, 9_000), d("base:arrow_flint", 1, 3, 6_500)] },
    NightMobSpec { kind: "base:spark_burst", max_hp: 18, speed_mm_s: 2_600, attack_range_mm: 3_000, damage: 10, attack: NightMobAttack::Burst { blast_radius_mm: 4_000, fuse_ms: 1_500 },
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:burst_powder", 1, 2, 8_000), d("base:sulfur", 1, 1, 2_500)] },
];

/// 纯底座 4 类被动动物：草甸牛、草甸羊、山脊野猪、庭院羽禽。
#[rustfmt::skip]
pub const PASSIVE_ANIMALS: [PassiveAnimalSpec; 4] = [
    PassiveAnimalSpec { kind: "base:meadow_cow", max_hp: 10, speed_mm_s: 1_900, attract_items: &["base:wheat_bundle"],
        breed_cooldown_ms: 300_000, growth_ms: 1_200_000, drops: &[d("base:raw_meat", 1, 3, 10_000), d("base:leather", 0, 2, 7_500)] },
    PassiveAnimalSpec { kind: "base:meadow_sheep", max_hp: 10, speed_mm_s: 2_000, attract_items: &["base:wheat_bundle"],
        breed_cooldown_ms: 300_000, growth_ms: 1_200_000, drops: &[d("base:raw_meat", 1, 2, 10_000), d("base:cloth_white", 1, 2, 10_000)] },
    PassiveAnimalSpec { kind: "base:ridge_boar", max_hp: 14, speed_mm_s: 2_200, attract_items: &["base:root_tuber", "base:sweet_berry"],
        breed_cooldown_ms: 300_000, growth_ms: 1_200_000, drops: &[d("base:raw_meat", 1, 3, 10_000), d("base:leather", 1, 2, 7_500)] },
    PassiveAnimalSpec { kind: "base:farm_fowl", max_hp: 6, speed_mm_s: 2_100, attract_items: &["base:grain_seed"],
        breed_cooldown_ms: 240_000, growth_ms: 900_000, drops: &[d("base:raw_meat", 1, 1, 10_000), d("base:egg", 1, 1, 5_000)] },
];

/// 按种类键名查询夜间敌怪规格。
pub fn night_mob_spec(kind: &str) -> Option<&'static NightMobSpec> {
    NIGHT_MOBS.iter().find(|s| s.kind == kind)
}

/// 按种类键名查询被动动物规格。
pub fn passive_animal_spec(kind: &str) -> Option<&'static PassiveAnimalSpec> {
    PASSIVE_ANIMALS.iter().find(|s| s.kind == kind)
}

/// 检查物品是否直接属于该被动动物的繁殖引诱列表。
pub fn accepts_breed_item(spec: &PassiveAnimalSpec, item: &str) -> bool {
    spec.attract_items.contains(&item)
}

/// 按默认光照阈值与和平难度判定夜间敌怪是否允许刷新。
#[cfg_attr(not(test), allow(dead_code))]
pub fn can_spawn_night_mob(sky_light: u8, block_light: u8, peaceful: bool) -> bool {
    !peaceful
        && sky_light == DEFAULT_MAX_SPAWN_SKY_LIGHT
        && block_light == DEFAULT_MAX_SPAWN_BLOCK_LIGHT
}

/// 按指定敌怪规格的光照阈值与和平难度判定是否允许刷新。
pub fn can_spawn_mob_spec(
    spec: &NightMobSpec,
    sky_light: u8,
    block_light: u8,
    peaceful: bool,
) -> bool {
    !peaceful && sky_light <= spec.max_sky_light && block_light <= spec.max_block_light
}

pub(super) fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// 基于世界种子与 64 位格子坐标 [`Coord`] 的纯确定性掉落结算。
pub fn roll_drops_deterministic(seed: u64, pos: [Coord; 3], table: &[DropRule]) -> Vec<RolledDrop> {
    let base = mix64(
        seed ^ mix64(pos[0] as u64)
            ^ mix64((pos[1] as u64).rotate_left(21))
            ^ mix64((pos[2] as u64).rotate_left(42)),
    );
    let mut out = Vec::with_capacity(table.len());
    for (idx, rule) in table.iter().enumerate() {
        if rule.chance_bps == 0 || rule.max_count == 0 {
            continue;
        }
        let h = mix64(base ^ (idx as u64).wrapping_mul(0x517c_c1b7_2722_0a95));
        if rule.chance_bps < CHANCE_BPS_FULL
            && (h % u64::from(CHANCE_BPS_FULL)) as u16 >= rule.chance_bps
        {
            continue;
        }
        let lo = rule.min_count.min(rule.max_count);
        let span = u64::from(rule.max_count - lo) + 1;
        let count = lo + (mix64(h ^ 0x6a09_e667_f3bc_c908) % span) as u16;
        if count > 0 {
            out.push(RolledDrop {
                item: rule.item,
                count,
            });
        }
    }
    out
}

/// 双亲喂食、繁殖冷却与幼体成熟判定状态（纯整数毫秒游戏时钟）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreedPairState {
    /// 亲本 A 最近一次喂食的游戏时刻（毫秒）。
    pub parent_a_fed_at_ms: Option<u64>,
    /// 亲本 B 最近一次喂食的游戏时刻（毫秒）。
    pub parent_b_fed_at_ms: Option<u64>,
    /// 最近一次完成繁殖的游戏时刻（毫秒）。
    pub last_bred_at_ms: Option<u64>,
    /// 当前未成熟幼体的出生时刻（毫秒）。
    pub offspring_born_at_ms: Option<u64>,
    /// 繁殖冷却时长（毫秒）。
    pub cooldown_ms: u64,
    /// 幼体成长时长（毫秒）。
    pub growth_ms: u64,
}

impl BreedPairState {
    /// 以指定冷却与成长时长创建配对状态。
    pub const fn new(cooldown_ms: u64, growth_ms: u64) -> Self {
        Self {
            parent_a_fed_at_ms: None,
            parent_b_fed_at_ms: None,
            last_bred_at_ms: None,
            offspring_born_at_ms: None,
            cooldown_ms,
            growth_ms,
        }
    }
    /// 从被动动物规格创建配对状态。
    pub const fn from_spec(spec: &PassiveAnimalSpec) -> Self {
        Self::new(spec.breed_cooldown_ms, spec.growth_ms)
    }
    /// 给定时刻是否仍处于繁殖冷却中。
    pub fn is_on_cooldown(&self, now_ms: u64) -> bool {
        self.last_bred_at_ms
            .is_some_and(|t| now_ms.saturating_sub(t) < self.cooldown_ms)
    }
    fn feed_slot(on_cooldown: bool, slot: &mut Option<u64>, now_ms: u64) -> bool {
        if on_cooldown {
            return false;
        }
        *slot = Some(now_ms);
        true
    }
    /// 记录亲本 A 喂食时刻。
    pub fn feed_parent_a(&mut self, now_ms: u64) -> bool {
        Self::feed_slot(
            self.is_on_cooldown(now_ms),
            &mut self.parent_a_fed_at_ms,
            now_ms,
        )
    }
    /// 记录亲本 B 喂食时刻。
    pub fn feed_parent_b(&mut self, now_ms: u64) -> bool {
        Self::feed_slot(
            self.is_on_cooldown(now_ms),
            &mut self.parent_b_fed_at_ms,
            now_ms,
        )
    }
    /// 当双亲均已喂食且不在冷却中时触发繁殖。
    pub fn try_breed(&mut self, now_ms: u64) -> bool {
        if self.is_on_cooldown(now_ms)
            || self.parent_a_fed_at_ms.is_none()
            || self.parent_b_fed_at_ms.is_none()
        {
            return false;
        }
        self.parent_a_fed_at_ms = None;
        self.parent_b_fed_at_ms = None;
        self.last_bred_at_ms = Some(now_ms);
        self.offspring_born_at_ms = Some(now_ms);
        true
    }
    /// 幼体在给定时刻是否已成熟。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_offspring_mature(&self, now_ms: u64) -> bool {
        self.offspring_born_at_ms
            .is_some_and(|t| now_ms.saturating_sub(t) >= self.growth_ms)
    }
    /// 若幼体已成熟则清除出生记录并返回 `true`。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn consume_mature_offspring(&mut self, now_ms: u64) -> bool {
        if !self.is_offspring_mature(now_ms) {
            return false;
        }
        self.offspring_born_at_ms = None;
        true
    }
}
