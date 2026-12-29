//! 无可选 `combat` 特性时供纯底座复用的确定性战斗辅助。
//!
//! 仅包含无副作用的纯计算：下落暴击、正面扇区盾牌格挡/减伤与耐久消耗、
//! 以及归一化水平击退向量计算。

#![allow(dead_code)]

#[allow(unused_imports)]
pub(in crate::authority) use super::base_combat_extra::{
    attack_charge_permille, is_full_charge_permille, resolve_shield_hit_with_break,
    scale_charged_damage, sweep_hit_targets, ShieldHitOutcome, DEFAULT_SWEEP_TARGETS,
    FALL_CRIT_PARTICLE, SHIELD_DISABLE_MS, SWEEP_RADIUS_MM,
};

/// 盾牌正面格挡扇区半角余弦：120° 扇区即 `|θ| <= 60°`，`cos(60°) = 0.5`。
const SHIELD_FRONT_COS: f64 = 0.5;
/// 角度边界浮点容差，避免恰好 60° 时因三角函数舍入误差漏判。
const SHIELD_COS_EPS: f64 = 1e-9;
/// 完全格挡的小额伤害阈值（含）。
const SMALL_HIT_FULL_BLOCK: u32 = 3;
/// 大额伤害格挡后的承伤比例（减伤 66%，保留 34%）。
const SHIELD_THROUGH_PCT: u64 = 34;
/// 方向向量退化判定阈值。
const MIN_DIR_LEN: f64 = 1e-6;

/// 判定当前攻击是否触发下落暴击。
///
/// 条件：离地、正在下落（`vel_y < 0`）、不在水中且不在攀爬。
#[must_use]
pub(in crate::authority) fn is_fall_crit(
    on_ground: bool,
    vel_y: f64,
    in_water: bool,
    climbing: bool,
) -> bool {
    !on_ground && !in_water && !climbing && vel_y.is_finite() && vel_y < 0.0
}

/// 按 1.5×（向上取整）应用下落暴击伤害；使用整数算术保证跨平台确定性。
#[must_use]
pub(in crate::authority) fn apply_fall_crit(base_dmg: u32, crit: bool) -> u32 {
    if !crit {
        return base_dmg;
    }
    let scaled = (u64::from(base_dmg) * 3).div_ceil(2);
    scaled.min(u64::from(u32::MAX)) as u32
}

/// 判定举盾中的防守方是否能从正面 120° 扇区格挡来自 `(hit_from_dx, hit_from_dz)` 的攻击。
///
/// 偏航角朝向与 `client/play` 及 `combat/on/shields.rs` 一致：`(sin(yaw), -cos(yaw))`。
#[must_use]
pub(in crate::authority) fn shield_blocks_hit(
    defender_yaw_rad: f64,
    hit_from_dx: f64,
    hit_from_dz: f64,
    raising_shield: bool,
) -> bool {
    if !raising_shield
        || !defender_yaw_rad.is_finite()
        || !hit_from_dx.is_finite()
        || !hit_from_dz.is_finite()
    {
        return false;
    }
    let len = (hit_from_dx * hit_from_dx + hit_from_dz * hit_from_dz).sqrt();
    if len <= MIN_DIR_LEN {
        return false;
    }
    let (fx, fz) = defender_yaw_rad.sin_cos();
    let forward = (fx, -fz);
    let dot = forward.0 * hit_from_dx + forward.1 * hit_from_dz;
    dot / len >= SHIELD_FRONT_COS - SHIELD_COS_EPS
}

/// 结算一次正面盾牌格挡，返回 `(实际承伤, 剩余耐久)`。
///
/// - 耐久为 0 或原伤为 0 时直接返回 `(raw_dmg, shield_durability)`。
/// - 小额伤害（`<= 3`）完全格挡。
/// - 其余伤害减伤 66%（保留 34% 并向下取整）。
/// - 耐久按本次原伤扣减并饱和到 0。
#[must_use]
pub(in crate::authority) fn resolve_shield_block(
    raw_dmg: u32,
    shield_durability: u32,
) -> (u32, u32) {
    if shield_durability == 0 || raw_dmg == 0 {
        return (raw_dmg, shield_durability);
    }
    let taken = if raw_dmg <= SMALL_HIT_FULL_BLOCK {
        0
    } else {
        ((u64::from(raw_dmg) * SHIELD_THROUGH_PCT) / 100) as u32
    };
    let remaining = shield_durability.saturating_sub(raw_dmg);
    (taken, remaining)
}

/// 计算归一化后的击退速度向量（mm/s）：`[vx, vertical_mm_s, vz]`。
///
/// 当水平方向退化（零向量或非有限值）时回退为纯竖直分量 `[0, vertical_mm_s, 0]`。
#[must_use]
pub(in crate::authority) fn base_knockback_mm_s(
    dx: f64,
    dz: f64,
    strength_mm_s: i32,
    vertical_mm_s: i32,
) -> [i32; 3] {
    if !dx.is_finite() || !dz.is_finite() {
        return [0, vertical_mm_s, 0];
    }
    let len = (dx * dx + dz * dz).sqrt();
    if len <= MIN_DIR_LEN {
        return [0, vertical_mm_s, 0];
    }
    let scale = f64::from(strength_mm_s.max(0)) / len;
    let vx = (dx * scale)
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    let vz = (dz * scale)
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    [vx, vertical_mm_s, vz]
}

/// 判断物品键是否属于盾牌类（含 `base:shield_wood` / `shield_wood` 及 `shield_*` / `*_shield`）。
#[must_use]
pub(in crate::authority) fn is_shield_item_key(key: &str) -> bool {
    let bare = key.strip_prefix("base:").unwrap_or(key);
    bare == "shield_wood" || bare.starts_with("shield_") || bare.ends_with("_shield")
}

/// 综合核查持盾、朝向与耐久后结算一次敌怪命中，返回 `(实际承伤, 剩余耐久, 是否触发格挡)`。
#[must_use]
pub(in crate::authority) fn resolve_mob_hit_shield(
    defender_yaw_rad: f64,
    attacker_dx: f64,
    attacker_dz: f64,
    raw_dmg: u32,
    holding_shield: bool,
    shield_durability: u32,
) -> (u32, u32, bool) {
    if !holding_shield
        || shield_durability == 0
        || raw_dmg == 0
        || !shield_blocks_hit(defender_yaw_rad, attacker_dx, attacker_dz, true)
    {
        return (raw_dmg, shield_durability, false);
    }
    let (taken, remaining) = resolve_shield_block(raw_dmg, shield_durability);
    (taken, remaining, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI};

    #[test]
    fn fall_crit_requires_airborne_falling_dry_unclimbing() {
        assert!(is_fall_crit(false, -0.5, false, false));
        assert!(!is_fall_crit(true, -0.5, false, false));
        assert!(!is_fall_crit(false, 0.0, false, false));
        assert!(!is_fall_crit(false, 1.2, false, false));
        assert!(!is_fall_crit(false, -0.5, true, false));
        assert!(!is_fall_crit(false, -0.5, false, true));
        assert!(!is_fall_crit(false, f64::NAN, false, false));
        assert!(!is_fall_crit(false, f64::NEG_INFINITY, false, false));
    }

    #[test]
    fn apply_fall_crit_scales_and_rounds_up_without_overflow() {
        assert_eq!(apply_fall_crit(10, false), 10);
        assert_eq!(apply_fall_crit(0, true), 0);
        assert_eq!(apply_fall_crit(1, true), 2);
        assert_eq!(apply_fall_crit(2, true), 3);
        assert_eq!(apply_fall_crit(3, true), 5);
        assert_eq!(apply_fall_crit(4, true), 6);
        assert_eq!(apply_fall_crit(5, true), 8);
        assert_eq!(apply_fall_crit(u32::MAX, true), u32::MAX);
    }

    #[test]
    fn shield_blocks_front_120_degree_sector_only_when_raised() {
        // 朝北（yaw = 0 -> (0, -1)）：正北来袭格挡，正南/正东不格挡。
        assert!(shield_blocks_hit(0.0, 0.0, -2.0, true));
        assert!(!shield_blocks_hit(0.0, 0.0, -2.0, false));
        assert!(!shield_blocks_hit(0.0, 0.0, 2.0, true));
        assert!(!shield_blocks_hit(0.0, 2.0, 0.0, true));

        // 朝东（yaw = PI/2 -> (1, 0)）：正面与 ±60° 边界格挡，65° 外不格挡。
        assert!(shield_blocks_hit(FRAC_PI_2, 3.0, 0.0, true));
        let edge_dx = FRAC_PI_3.cos();
        let edge_dz = FRAC_PI_3.sin();
        assert!(shield_blocks_hit(FRAC_PI_2, edge_dx, edge_dz, true));
        assert!(shield_blocks_hit(FRAC_PI_2, edge_dx, -edge_dz, true));
        let outside = (65.0_f64).to_radians();
        assert!(!shield_blocks_hit(
            FRAC_PI_2,
            outside.cos(),
            outside.sin(),
            true
        ));

        // 背面（yaw = -PI/2 -> (-1, 0)）与退化输入均不格挡。
        assert!(!shield_blocks_hit(-FRAC_PI_2, 1.0, 0.0, true));
        assert!(!shield_blocks_hit(PI, 0.0, 0.0, true));
        assert!(!shield_blocks_hit(f64::NAN, 1.0, 0.0, true));
    }

    #[test]
    fn resolve_shield_block_handles_small_large_and_depleted() {
        assert_eq!(resolve_shield_block(0, 10), (0, 10));
        assert_eq!(resolve_shield_block(3, 10), (0, 7));
        assert_eq!(resolve_shield_block(10, 20), (3, 10));
        assert_eq!(resolve_shield_block(100, 200), (34, 100));
        assert_eq!(resolve_shield_block(10, 4), (3, 0));
        assert_eq!(resolve_shield_block(10, 0), (10, 0));
    }

    #[test]
    fn knockback_normalizes_horizontal_and_guards_zero_vector() {
        assert_eq!(
            base_knockback_mm_s(3.0, 4.0, 4_000, 2_000),
            [2_400, 2_000, 3_200]
        );
        assert_eq!(
            base_knockback_mm_s(-1.0, 0.0, 5_000, 1_500),
            [-5_000, 1_500, 0]
        );
        assert_eq!(base_knockback_mm_s(0.0, 0.0, 4_000, 2_000), [0, 2_000, 0]);
        assert_eq!(
            base_knockback_mm_s(f64::NAN, 1.0, 4_000, 2_000),
            [0, 2_000, 0]
        );
        assert_eq!(base_knockback_mm_s(1.0, 0.0, -500, 1_000), [0, 1_000, 0]);
    }

    #[test]
    fn resolve_mob_hit_shield_checks_key_facing_and_durability() {
        assert!(is_shield_item_key("shield_wood"));
        assert!(is_shield_item_key("base:shield_wood"));
        assert!(is_shield_item_key("base:shield_steel"));
        assert!(is_shield_item_key("oak_shield"));
        assert!(!is_shield_item_key("wooden_sword"));

        // 朝北（yaw = 0 -> (0, -1)），正北来袭格挡并扣减耐久。
        assert_eq!(
            resolve_mob_hit_shield(0.0, 0.0, -2.0, 10, true, 100),
            (3, 90, true)
        );
        assert_eq!(
            resolve_mob_hit_shield(0.0, 0.0, -2.0, 3, true, 100),
            (0, 97, true)
        );
        // 背击不格挡、不扣耐久。
        assert_eq!(
            resolve_mob_hit_shield(0.0, 0.0, 2.0, 10, true, 100),
            (10, 100, false)
        );
        // 未持盾或耐久耗尽时不格挡。
        assert_eq!(
            resolve_mob_hit_shield(0.0, 0.0, -2.0, 10, false, 100),
            (10, 100, false)
        );
        assert_eq!(
            resolve_mob_hit_shield(0.0, 0.0, -2.0, 10, true, 0),
            (10, 0, false)
        );
    }
}
