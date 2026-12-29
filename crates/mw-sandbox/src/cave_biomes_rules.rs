//! 六大地下特色洞穴生态的纯玩法规则契约。
//!
//! 涵盖晶簇 4 阶段生长、晶簇母岩不可移动/不可合成、滴水石/冰锥/硫晶刺伤害、
//! 冰锥光照/炽隙融落判定、硫池反胃气体、脆冰精准采集与寒袭者免疫、魂蕴触媒与古城战利品。

use mw_world::Coord;

/// 冰锥受光照融落阈值（光照强度达到此值即断裂坠落）。
pub const ICICLE_MELT_LIGHT: u8 = 5;
/// 冰锥最大悬垂长度（格）。
pub const ICICLE_MAX_LENGTH: u8 = 5;
/// 发光晶簇四个生长阶段对应的方块名称。
pub const CRYSTAL_STAGES: [&str; 4] = [
    "base:crystal_bud_1",
    "base:crystal_bud_2",
    "base:crystal_bud_3",
    "base:crystal_bud_4",
];

/// 返回指定晶簇生长阶段的下一阶段方块名（已满 4 阶则返回 `None`）。
pub fn next_crystal_stage(current: &str) -> Option<&'static str> {
    let idx = CRYSTAL_STAGES.iter().position(|&s| s == current)?;
    CRYSTAL_STAGES.get(idx + 1).copied()
}

/// 晶簇母岩是否可被活塞等机械移动：恒为 `false`。
pub const fn budding_crystal_movable() -> bool {
    false
}

/// 晶簇母岩是否可被配方合成：恒为 `false`。
pub const fn budding_crystal_craftable() -> bool {
    false
}

/// 滴水石锥失支撑坠落砸中实体时的伤害（按坠落格数递增，封顶 40）。
pub const fn dripstone_fall_damage(fall_dist_cells: i64) -> u32 {
    if fall_dist_cells <= 0 {
        return 0;
    }
    let dmg = 2_i64.saturating_add(fall_dist_cells.saturating_mul(2));
    if dmg > 40 {
        40
    } else {
        dmg as u32
    }
}

/// 实体摔落在尖锐石笋上受到的额外穿刺伤害（按坠落格数计算，封顶 50）。
pub const fn dripstone_land_damage(fall_dist_cells: i64) -> u32 {
    if fall_dist_cells <= 1 {
        return 0;
    }
    let dmg = (fall_dist_cells.saturating_sub(1)).saturating_mul(4);
    if dmg > 50 {
        50
    } else {
        dmg as u32
    }
}

/// 判定冰锥是否应断裂融落：受到光照 `>= 5` 或处于炽隙维度内即触发。
pub const fn icicle_should_melt(block_light: u8, in_cinder_rift: bool) -> bool {
    block_light >= ICICLE_MELT_LIGHT || in_cinder_rift
}

/// 冰锥断裂坠落伤害（按冰锥长度与坠落高度共同计算，封顶 36）。
pub const fn icicle_fall_damage(length: u8, fall_dist_cells: i64) -> u32 {
    if length == 0 || fall_dist_cells <= 0 {
        return 0;
    }
    let clamped = if length > ICICLE_MAX_LENGTH {
        ICICLE_MAX_LENGTH
    } else {
        length
    };
    let dmg = (clamped as i64).saturating_add(fall_dist_cells.saturating_mul(2));
    if dmg > 36 {
        36
    } else {
        dmg as u32
    }
}

/// 硫晶刺合并与坠落损伤（封顶 38）。
pub const fn sulfur_spike_damage(fall_dist_cells: i64, merged_len: u8) -> u32 {
    if fall_dist_cells <= 0 || merged_len == 0 {
        return 0;
    }
    let dmg = (merged_len as i64).saturating_add(fall_dist_cells.saturating_mul(2));
    if dmg > 38 {
        38
    } else {
        dmg as u32
    }
}

/// 判定硫池水下强效硫块是否散发反胃气体。
pub const fn sulfur_pool_applies_nausea(underwater: bool, has_potent_sulfur: bool) -> bool {
    underwater && has_potent_sulfur
}

/// 脆冰破坏时的掉落：仅精准采集可完整回收 `brittle_ice`。
pub const fn brittle_ice_drop(silk_touch: bool) -> Option<&'static str> {
    if silk_touch {
        Some("brittle_ice")
    } else {
        None
    }
}

/// 判定指定实体踩上脆冰时是否触发开裂碎落（寒袭者免疫）。
pub fn brittle_ice_breaks_for(entity_tag: &str) -> bool {
    entity_tag != "frost_stalker"
}

/// 魂蕴触媒吸收敌怪能量后转化为历练的数值（按敌怪基础历练 1:1 转化）。
pub const fn catalyst_exp_reward(mob_exp: u32) -> u32 {
    mob_exp
}

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn hash3_v2(seed: i64, purpose: u32, x: Coord, y: Coord, z: Coord) -> u64 {
    let mut h = mix64(seed as u64 ^ ((u64::from(purpose) << 32) | 2));
    h = mix64(h ^ x as u64);
    h = mix64(h ^ y as u64);
    mix64(h ^ z as u64)
}

fn below(h: u64, n: u64) -> u64 {
    ((u128::from(h) * u128::from(n)) >> 64) as u64
}

/// 深暗古城遗址宝箱战利品确定性抽取（与 `mw_worldgen::cave_ecology_city::ancient_city_loot` 逐位一致）。
pub fn ancient_city_chest_loot(seed: i64, pos: [Coord; 3]) -> Vec<(&'static str, u32)> {
    const SALT_ECOLOGY_LOOT: u32 = 0xEF6;
    let h = hash3_v2(seed, SALT_ECOLOGY_LOOT, pos[0], pos[1], pos[2]);
    let mut out = vec![("chiseled_soul_shale", 2 + below(h, 5) as u32)];
    if below(h.rotate_left(13), 100) < 75 {
        out.push(("echo_shard", 1 + below(h.rotate_left(21), 3) as u32));
    }
    if below(h.rotate_left(31), 100) < 45 {
        out.push(("swift_sneak_scroll", 1));
    }
    out
}
