//! 重锤砸击与风弹气爆规则（纯整数，单机与独立服务端共用）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]（毫米）；距离计算先做 `abs_diff` 再转 `i128` 平方，
//! 避免远坐标跨界溢出。

use mw_coord::Coord;

use crate::knockback::{blast_impulse, MAX_KNOCKBACK_SPEED_MM_S};

/// 触发重锤砸击增伤与免坠伤的最小坠落高度（毫米，1.5 格）。
pub const MACE_SMASH_MIN_FALL_MM: u64 = 1_500;
/// 重锤砸击震荡波半径（毫米，5 格）。
pub const MACE_SHOCKWAVE_RADIUS_MM: u64 = 5_000;
/// 重锤砸击基础震荡波强度。
pub const MACE_SHOCKWAVE_BASE_FORCE: u16 = 36;
/// 风爆词条每级增加的震荡波强度。
pub const MACE_WIND_BURST_FORCE_PER_LEVEL: u16 = 12;
/// 风爆词条每级提供的攻击者上弹初速（毫米每秒）。
pub const MACE_WIND_BURST_BOUNCE_MM_S: i32 = 4_500;
/// 重锤破甲词条每级削减的护甲比例（千分比，15%）。
pub const MACE_BREACH_PERMILLE_PER_LEVEL: u16 = 150;
/// 重锤砸击前 3 格每格增加的基础伤害。
const SMASH_TIER1_BLOCKS: u64 = 3;
const SMASH_TIER1_DMG: u64 = 4;
/// 重锤砸击第 4–8 格每格增加的基础伤害。
const SMASH_TIER2_BLOCKS: u64 = 5;
const SMASH_TIER2_DMG: u64 = 2;
/// 重锤砸击第 9 格及以上每格增加的基础伤害。
const SMASH_TIER3_DMG: u64 = 1;

/// 风弹气爆作用半径（毫米，3.5 格）。
pub const WIND_CHARGE_RADIUS_MM: u64 = 3_500;
/// 风弹气爆最大推力强度（对应近距离约 10 米/秒）。
pub const WIND_CHARGE_MAX_FORCE: u16 = 60;
/// 施放者被自身风弹命中的推力系数（千分比，高于普通目标便于跳砸机动）。
pub const WIND_CHARGE_SELF_PERMILLE: u16 = 1_200;

/// 重锤一次攻击的输入参数（不含世界读取，由宿主提供）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaceSmashInput {
    /// 武器基础伤害（例如 `WeaponSpec::base_damage`）。
    pub base_damage: u32,
    /// 攻击者在本次出手前已连续坠落的高度（毫米）。
    pub fall_mm: u64,
    /// 是否命中目标（未命中时不免坠伤、不触发震荡波与风爆回弹）。
    pub hit_target: bool,
    /// 重坠压迫（`heavy_density`）词条等级。
    pub density_level: u8,
    /// 破盾裂甲（`armor_breach`）词条等级。
    pub breach_level: u8,
    /// 风爆腾跃（`gale_burst`）词条等级。
    pub wind_burst_level: u8,
}

/// 重锤一次攻击的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaceSmashOutcome {
    /// 是否触发了坠落砸击。
    pub smashed: bool,
    /// 最终原始伤害（护甲减免前）。
    pub total_damage: u32,
    /// 因坠落与重坠词条增加的砸击伤害。
    pub bonus_damage: u32,
    /// 破甲削减的护甲效力千分比（`0..=1000`）。
    pub armor_reduction_permille: u16,
    /// 是否免除攻击者本次坠落伤害。
    pub negate_fall_damage: bool,
    /// 震荡波影响半径（毫米；未触发砸击时为 `0`）。
    pub shockwave_radius_mm: u64,
    /// 震荡波推力强度（未触发砸击时为 `0`）。
    pub shockwave_force: u16,
    /// 触发风爆后攻击者获得的竖直上弹初速（毫米每秒）。
    pub attacker_bounce_vy_mm_s: i32,
}

/// 计算重锤阶梯坠落增伤（不含基础伤害）。
pub fn mace_fall_bonus(fall_mm: u64, density_level: u8) -> u32 {
    if fall_mm < MACE_SMASH_MIN_FALL_MM {
        return 0;
    }
    let blocks = fall_mm / 1_000;
    let t1 = blocks.min(SMASH_TIER1_BLOCKS);
    let t2 = blocks
        .saturating_sub(SMASH_TIER1_BLOCKS)
        .min(SMASH_TIER2_BLOCKS);
    let t3 = blocks.saturating_sub(SMASH_TIER1_BLOCKS + SMASH_TIER2_BLOCKS);
    let tiered = t1
        .saturating_mul(SMASH_TIER1_DMG)
        .saturating_add(t2.saturating_mul(SMASH_TIER2_DMG))
        .saturating_add(t3.saturating_mul(SMASH_TIER3_DMG));
    let density = blocks.saturating_mul(u64::from(density_level));
    tiered.saturating_add(density).min(u64::from(u32::MAX)) as u32
}

/// 按破甲等级折算实际护甲减免后的伤害。
pub fn apply_mace_breach(armor_reduced: u32, armor_reduction_permille: u16) -> u32 {
    let keep = 1_000u64 - u64::from(armor_reduction_permille.min(1_000));
    (u64::from(armor_reduced) * keep / 1_000) as u32
}

/// 结算一次重锤出手。
pub fn resolve_mace_smash(input: MaceSmashInput) -> MaceSmashOutcome {
    let armor_reduction_permille = u16::from(input.breach_level)
        .saturating_mul(MACE_BREACH_PERMILLE_PER_LEVEL)
        .min(1_000);
    let smashed = input.hit_target && input.fall_mm >= MACE_SMASH_MIN_FALL_MM;
    if !smashed {
        return MaceSmashOutcome {
            smashed: false,
            total_damage: input.base_damage,
            bonus_damage: 0,
            armor_reduction_permille,
            negate_fall_damage: false,
            shockwave_radius_mm: 0,
            shockwave_force: 0,
            attacker_bounce_vy_mm_s: 0,
        };
    }
    let bonus_damage = mace_fall_bonus(input.fall_mm, input.density_level);
    let shockwave_force = MACE_SHOCKWAVE_BASE_FORCE.saturating_add(
        u16::from(input.wind_burst_level).saturating_mul(MACE_WIND_BURST_FORCE_PER_LEVEL),
    );
    let bounce = i64::from(input.wind_burst_level)
        .saturating_mul(i64::from(MACE_WIND_BURST_BOUNCE_MM_S))
        .min(MAX_KNOCKBACK_SPEED_MM_S) as i32;
    MaceSmashOutcome {
        smashed: true,
        total_damage: input.base_damage.saturating_add(bonus_damage),
        bonus_damage,
        armor_reduction_permille,
        negate_fall_damage: true,
        shockwave_radius_mm: MACE_SHOCKWAVE_RADIUS_MM,
        shockwave_force,
        attacker_bounce_vy_mm_s: bounce,
    }
}

/// 计算砸击震荡波或风弹对单个目标的推力向量（毫米每秒）。
///
/// 使用 64 位 [`Coord`] 差值并按距离线性衰减，超过 `radius_mm` 返回 `[0, 0, 0]`。
pub fn radial_air_impulse(
    center_mm: [Coord; 3],
    target_mm: [Coord; 3],
    radius_mm: u64,
    max_force: u16,
    resistance_permille: u16,
) -> [i32; 3] {
    if radius_mm == 0 || max_force == 0 {
        return [0, 0, 0];
    }
    let mut dist_sq: u128 = 0;
    let mut delta = [0i128; 3];
    for i in 0..3 {
        let d = i128::from(target_mm[i]) - i128::from(center_mm[i]);
        let abs = target_mm[i].abs_diff(center_mm[i]);
        if u128::from(abs) > u128::from(radius_mm) {
            return [0, 0, 0];
        }
        delta[i] = d;
        dist_sq = dist_sq.saturating_add(u128::from(abs).saturating_mul(u128::from(abs)));
    }
    let r_sq = u128::from(radius_mm).saturating_mul(u128::from(radius_mm));
    if dist_sq > r_sq {
        return [0, 0, 0];
    }
    let dist = dist_sq.isqrt() as u64;
    let atten_permille = (radius_mm - dist) * 1_000 / radius_mm;
    let force = (u64::from(max_force) * atten_permille / 1_000).max(1) as u16;
    // 将方向缩放到 i32 范围内再交给现有 blast_impulse 复用统一推力口径。
    let max_comp = delta.iter().map(|d| d.unsigned_abs()).max().unwrap_or(0);
    let push = if max_comp == 0 {
        [0, 1_000, 0]
    } else {
        delta.map(|d| (d * 1_000 / max_comp as i128) as i32)
    };
    blast_impulse(push, force, resistance_permille)
}

/// 结算风弹对目标的推力冲量（毫米每秒）。
pub fn wind_charge_impulse(
    center_mm: [Coord; 3],
    target_mm: [Coord; 3],
    is_caster: bool,
    resistance_permille: u16,
) -> [i32; 3] {
    let base_force = if is_caster {
        (u32::from(WIND_CHARGE_MAX_FORCE) * u32::from(WIND_CHARGE_SELF_PERMILLE) / 1_000) as u16
    } else {
        WIND_CHARGE_MAX_FORCE
    };
    radial_air_impulse(
        center_mm,
        target_mm,
        WIND_CHARGE_RADIUS_MM,
        base_force,
        resistance_permille,
    )
}

/// 可被风弹远程触发的方块交互类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindTriggerKind {
    /// 按钮（触发短脉冲）。
    Button,
    /// 拉杆（翻转开关）。
    Lever,
    /// 普通木门（翻转开合）。
    Door,
    /// 普通活板门（翻转开合）。
    Trapdoor,
    /// 钟（敲响并广播震动）。
    Bell,
}

/// 判定物品/方块键是否可由风弹远程触发。
pub fn wind_trigger_kind(block_key: &str) -> Option<WindTriggerKind> {
    match block_key {
        "button" | "stone_button" | "wood_button" => Some(WindTriggerKind::Button),
        "lever" => Some(WindTriggerKind::Lever),
        "door" | "wood_door" => Some(WindTriggerKind::Door),
        "trapdoor" | "wood_trapdoor" => Some(WindTriggerKind::Trapdoor),
        "bell" => Some(WindTriggerKind::Bell),
        _ => None,
    }
}
