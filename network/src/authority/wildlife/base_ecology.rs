//! 纯底座夜间敌怪与被动动物生态最小规则（近战/远程/爆裂与繁殖）。
//! 坐标固定 64 位 [`Coord`]，时间用整数毫秒，无可选特性或浮点随机依赖。

use mw_world::Coord;

pub const DEFAULT_MAX_SPAWN_SKY_LIGHT: u8 = 7;
pub const DEFAULT_MAX_SPAWN_BLOCK_LIGHT: u8 = 7;
pub const CHANCE_BPS_FULL: u16 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropRule {
    pub item: &'static str,
    pub min_count: u16,
    pub max_count: u16,
    pub chance_bps: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RolledDrop {
    pub item: &'static str,
    pub count: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightMobAttack {
    Melee,
    Ranged { projectile_speed_mm_s: u32 },
    Burst { blast_radius_mm: u32, fuse_ms: u64 },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightMobSpec {
    pub kind: &'static str,
    pub max_hp: u32,
    pub speed_mm_s: u32,
    pub attack_range_mm: u32,
    pub damage: u32,
    pub attack: NightMobAttack,
    pub max_sky_light: u8,
    pub max_block_light: u8,
    pub drops: &'static [DropRule],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveAnimalSpec {
    pub kind: &'static str,
    pub max_hp: u32,
    pub speed_mm_s: u32,
    pub attract_items: &'static [&'static str],
    pub breed_cooldown_ms: u64,
    pub growth_ms: u64,
    pub drops: &'static [DropRule],
}
#[rustfmt::skip]
const fn d(item: &'static str, min_count: u16, max_count: u16, chance_bps: u16) -> DropRule { DropRule { item, min_count, max_count, chance_bps } }

/// 纯底座 3 类夜间敌怪：暗夜行者（近战）、枯骨射手（远程）、爆裂萤体（爆裂）。
#[rustfmt::skip]
pub const NIGHT_MOBS: [NightMobSpec; 3] = [
    NightMobSpec { kind: "base:night_stalker", max_hp: 20, speed_mm_s: 2_800, attack_range_mm: 1_500, damage: 4, attack: NightMobAttack::Melee,
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:shadow_fiber", 1, 2, 8_500), d("base:iron_scrap", 1, 1, 1_500)] },
    NightMobSpec { kind: "base:bone_archer", max_hp: 16, speed_mm_s: 2_400, attack_range_mm: 14_000, damage: 3, attack: NightMobAttack::Ranged { projectile_speed_mm_s: 24_000 },
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:dry_bone", 1, 2, 9_000), d("base:wood_arrow", 1, 3, 6_500)] },
    NightMobSpec { kind: "base:spark_burst", max_hp: 18, speed_mm_s: 2_600, attack_range_mm: 3_000, damage: 10, attack: NightMobAttack::Burst { blast_radius_mm: 4_000, fuse_ms: 1_500 },
        max_sky_light: DEFAULT_MAX_SPAWN_SKY_LIGHT, max_block_light: DEFAULT_MAX_SPAWN_BLOCK_LIGHT,
        drops: &[d("base:ember_dust", 1, 2, 8_000), d("base:blast_shard", 1, 1, 2_500)] },
];

/// 纯底座 3 类被动动物：草甸羊、山脊野猪、庭院羽禽。
#[rustfmt::skip]
pub const PASSIVE_ANIMALS: [PassiveAnimalSpec; 3] = [
    PassiveAnimalSpec { kind: "base:meadow_sheep", max_hp: 10, speed_mm_s: 2_000, attract_items: &["base:wheat_bundle"],
        breed_cooldown_ms: 300_000, growth_ms: 1_200_000, drops: &[d("base:raw_mutton", 1, 2, 10_000), d("base:soft_wool", 1, 2, 10_000)] },
    PassiveAnimalSpec { kind: "base:ridge_boar", max_hp: 14, speed_mm_s: 2_200, attract_items: &["base:root_tuber", "base:sweet_berry"],
        breed_cooldown_ms: 300_000, growth_ms: 1_200_000, drops: &[d("base:raw_pork", 1, 3, 10_000), d("base:tough_hide", 1, 2, 7_500)] },
    PassiveAnimalSpec { kind: "base:farm_fowl", max_hp: 6, speed_mm_s: 2_100, attract_items: &["base:grain_seed"],
        breed_cooldown_ms: 240_000, growth_ms: 900_000, drops: &[d("base:raw_poultry", 1, 1, 10_000), d("base:light_feather", 1, 2, 8_500), d("base:farm_egg", 1, 1, 5_000)] },
];

pub fn night_mob_spec(kind: &str) -> Option<&'static NightMobSpec> {
    NIGHT_MOBS.iter().find(|s| s.kind == kind)
}

pub fn passive_animal_spec(kind: &str) -> Option<&'static PassiveAnimalSpec> {
    PASSIVE_ANIMALS.iter().find(|s| s.kind == kind)
}

pub fn accepts_breed_item(spec: &PassiveAnimalSpec, item: &str) -> bool {
    spec.attract_items.contains(&item)
}

pub fn can_spawn_night_mob(sky_light: u8, block_light: u8, peaceful: bool) -> bool {
    !peaceful
        && sky_light <= DEFAULT_MAX_SPAWN_SKY_LIGHT
        && block_light <= DEFAULT_MAX_SPAWN_BLOCK_LIGHT
}

pub fn can_spawn_mob_spec(
    spec: &NightMobSpec,
    sky_light: u8,
    block_light: u8,
    peaceful: bool,
) -> bool {
    !peaceful && sky_light <= spec.max_sky_light && block_light <= spec.max_block_light
}

fn mix64(mut x: u64) -> u64 {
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
    pub parent_a_fed_at_ms: Option<u64>,
    pub parent_b_fed_at_ms: Option<u64>,
    pub last_bred_at_ms: Option<u64>,
    pub offspring_born_at_ms: Option<u64>,
    pub cooldown_ms: u64,
    pub growth_ms: u64,
}

impl BreedPairState {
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
    pub const fn from_spec(spec: &PassiveAnimalSpec) -> Self {
        Self::new(spec.breed_cooldown_ms, spec.growth_ms)
    }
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
    pub fn feed_parent_a(&mut self, now_ms: u64) -> bool {
        Self::feed_slot(
            self.is_on_cooldown(now_ms),
            &mut self.parent_a_fed_at_ms,
            now_ms,
        )
    }
    pub fn feed_parent_b(&mut self, now_ms: u64) -> bool {
        Self::feed_slot(
            self.is_on_cooldown(now_ms),
            &mut self.parent_b_fed_at_ms,
            now_ms,
        )
    }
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
    pub fn is_offspring_mature(&self, now_ms: u64) -> bool {
        self.offspring_born_at_ms
            .is_some_and(|t| now_ms.saturating_sub(t) >= self.growth_ms)
    }
    pub fn consume_mature_offspring(&mut self, now_ms: u64) -> bool {
        if !self.is_offspring_mature(now_ms) {
            return false;
        }
        self.offspring_born_at_ms = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_cover_all_roles_and_lookups() {
        assert_eq!(NIGHT_MOBS.len(), 3);
        let stalker = night_mob_spec("base:night_stalker").unwrap();
        let archer = night_mob_spec("base:bone_archer").unwrap();
        let burst = night_mob_spec("base:spark_burst").unwrap();
        assert!(matches!(stalker.attack, NightMobAttack::Melee));
        assert!(matches!(archer.attack, NightMobAttack::Ranged { .. }));
        assert!(matches!(burst.attack, NightMobAttack::Burst { .. }));
        assert!(NIGHT_MOBS
            .iter()
            .all(|m| m.max_hp > 0 && !m.drops.is_empty()));
        assert_eq!(PASSIVE_ANIMALS.len(), 3);
        let sheep = passive_animal_spec("base:meadow_sheep").unwrap();
        assert!(accepts_breed_item(sheep, "base:wheat_bundle"));
        assert!(!accepts_breed_item(sheep, "base:grain_seed"));
        assert!(PASSIVE_ANIMALS
            .iter()
            .all(|a| a.breed_cooldown_ms > 0 && !a.drops.is_empty()));
    }

    #[test]
    fn spawn_light_and_peaceful_gate() {
        assert!(can_spawn_night_mob(0, 0, false));
        assert!(can_spawn_night_mob(7, 7, false));
        assert!(!can_spawn_night_mob(8, 0, false));
        assert!(!can_spawn_night_mob(0, 8, false));
        assert!(!can_spawn_night_mob(0, 0, true));
        let spec = night_mob_spec("base:spark_burst").unwrap();
        assert!(can_spawn_mob_spec(spec, 7, 7, false));
        assert!(!can_spawn_mob_spec(spec, 8, 7, false));
        assert!(!can_spawn_mob_spec(spec, 0, 0, true));
    }

    #[test]
    fn drops_deterministic_and_coord_64() {
        let table = [
            d("base:guaranteed", 2, 4, CHANCE_BPS_FULL),
            d("base:never", 1, 5, 0),
        ];
        let far: [Coord; 3] = [1_000_000_000_000, 64, -9_000_000_000_000];
        let got = roll_drops_deterministic(42, far, &table);
        assert_eq!(got, roll_drops_deterministic(42, far, &table));
        assert!((2..=4).contains(
            &got.iter()
                .find(|r| r.item == "base:guaranteed")
                .unwrap()
                .count
        ));
        assert!(got.iter().all(|r| r.item != "base:never"));
    }

    #[test]
    fn breed_pair_cooldown_and_maturity() {
        let fowl = passive_animal_spec("base:farm_fowl").unwrap();
        let mut p = BreedPairState::from_spec(fowl);
        assert!(!p.try_breed(1_000));
        assert!(p.feed_parent_a(1_000));
        assert!(!p.try_breed(1_100));
        assert!(p.feed_parent_b(1_200));
        assert!(p.try_breed(1_500));
        assert!(p.is_on_cooldown(1_500 + fowl.breed_cooldown_ms - 1));
        assert!(!p.feed_parent_a(2_000));
        assert!(!p.is_offspring_mature(1_500 + fowl.growth_ms - 1));
        assert!(p.is_offspring_mature(1_500 + fowl.growth_ms));
        assert!(p.consume_mature_offspring(1_500 + fowl.growth_ms));
        assert!(!p.consume_mature_offspring(1_500 + fowl.growth_ms + 1));
        let ready = 1_500 + fowl.breed_cooldown_ms;
        assert!(p.feed_parent_a(ready) && p.feed_parent_b(ready) && p.try_breed(ready));
    }
}
