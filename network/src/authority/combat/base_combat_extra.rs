//! 纯底座确定性战斗扩展：蓄力比例、满蓄力剑类横扫、破盾 5 秒禁用与暴击星形粒子标识。

#![allow(dead_code)]

use super::base_combat::resolve_mob_hit_shield;
use mw_coord::Coord;

/// 斧击破盾后禁用盾牌的游戏毫秒数（5 秒）。
pub(in crate::authority) const SHIELD_DISABLE_MS: u64 = 5_000;
/// 满蓄力横扫水平作用半径（毫米，2.5 格）。
pub(in crate::authority) const SWEEP_RADIUS_MM: i64 = 2_500;
/// 满蓄力默认最多波及的额外目标数。
pub(in crate::authority) const DEFAULT_SWEEP_TARGETS: u8 = 3;
/// 下落暴击对应的星形粒子标识（供客户端渲染消费）。
pub(in crate::authority) const FALL_CRIT_PARTICLE: &str = "crit_star";

/// 含破盾禁用判定的盾牌格挡结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct ShieldHitOutcome {
    /// 格挡后的实际承伤。
    pub damage: u32,
    /// 格挡后的剩余耐久。
    pub remaining_durability: u32,
    /// 本次是否成功格挡。
    pub blocked: bool,
    /// 是否触发了破盾（禁用盾牌 5 秒）。
    pub shield_broken: bool,
    /// 结算后的盾牌禁用截止时刻（游戏毫秒）。
    pub disabled_until_ms: u64,
}

/// 计算近战攻击蓄力进度千分比（`0..=1000`）。
#[must_use]
pub(in crate::authority) fn attack_charge_permille(elapsed_ms: u64, cooldown_ms: u32) -> u16 {
    if cooldown_ms == 0 {
        return 1_000;
    }
    ((elapsed_ms.saturating_mul(1_000)) / u64::from(cooldown_ms)).min(1_000) as u16
}

/// 判定是否达到满蓄力（允许横扫与全额伤害）。
#[must_use]
pub(in crate::authority) const fn is_full_charge_permille(charge_permille: u16) -> bool {
    charge_permille >= 1_000
}

/// 按蓄力进度纯整数缩放基础伤害：`200‰ + 800‰ * (charge/1000)^2`。
#[must_use]
pub(in crate::authority) fn scale_charged_damage(base_damage: u32, charge_permille: u16) -> u32 {
    if base_damage == 0 {
        return 0;
    }
    let c = u128::from(charge_permille.min(1_000));
    let mult = 200u128 + (800u128 * c * c) / 1_000_000u128;
    ((u128::from(base_damage) * mult + 500) / 1_000)
        .max(1)
        .min(u128::from(u32::MAX)) as u32
}

/// 结算含禁用冷却与斧击破盾的盾牌格挡。
#[allow(clippy::too_many_arguments)]
#[must_use]
pub(in crate::authority) fn resolve_shield_hit_with_break(
    defender_yaw_rad: f64,
    attacker_dx: f64,
    attacker_dz: f64,
    raw_dmg: u32,
    holding_shield: bool,
    shield_durability: u32,
    shield_disabled_until_ms: u64,
    now_ms: u64,
    attacker_breaks_shield: bool,
) -> ShieldHitOutcome {
    if now_ms < shield_disabled_until_ms {
        return ShieldHitOutcome {
            damage: raw_dmg,
            remaining_durability: shield_durability,
            blocked: false,
            shield_broken: false,
            disabled_until_ms: shield_disabled_until_ms,
        };
    }
    let (damage, remaining_durability, blocked) = resolve_mob_hit_shield(
        defender_yaw_rad,
        attacker_dx,
        attacker_dz,
        raw_dmg,
        holding_shield,
        shield_durability,
    );
    let shield_broken = blocked && attacker_breaks_shield;
    let disabled_until_ms = if shield_broken {
        now_ms.saturating_add(SHIELD_DISABLE_MS)
    } else {
        shield_disabled_until_ms
    };
    ShieldHitOutcome {
        damage,
        remaining_durability,
        blocked,
        shield_broken,
        disabled_until_ms,
    }
}

/// 从候选目标中选择受满蓄力横扫波及的额外目标（按编号升序、水平距离 <= 2.5 格）。
#[must_use]
pub(in crate::authority) fn sweep_hit_targets(
    primary_id: u64,
    primary_pos_mm: [Coord; 3],
    candidates: &[(u64, [Coord; 3])],
    max_targets: u8,
    base_damage: u32,
    sweep_permille: u16,
) -> Vec<(u64, u32)> {
    if max_targets == 0 || base_damage == 0 || sweep_permille == 0 {
        return Vec::new();
    }
    let dmg = ((u64::from(base_damage) * u64::from(sweep_permille.min(1_000))) / 1_000)
        .max(1)
        .min(u64::from(u32::MAX)) as u32;
    let r = SWEEP_RADIUS_MM as u128;
    let r_sq = r * r;
    let mut hits: Vec<u64> = candidates
        .iter()
        .filter(|&&(id, pos)| {
            if id == primary_id {
                return false;
            }
            let dy = pos[1].abs_diff(primary_pos_mm[1]);
            let dx = pos[0].abs_diff(primary_pos_mm[0]) as u128;
            let dz = pos[2].abs_diff(primary_pos_mm[2]) as u128;
            dy <= 2_000 && dx <= r && dz <= r && dx * dx + dz * dz <= r_sq
        })
        .map(|&(id, _)| id)
        .collect();
    hits.sort_unstable();
    hits.truncate(usize::from(max_targets));
    hits.into_iter().map(|id| (id, dmg)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charge_scaling_and_full_charge_threshold_are_deterministic() {
        assert_eq!(attack_charge_permille(0, 625), 0);
        assert_eq!(attack_charge_permille(312, 625), 499);
        assert_eq!(attack_charge_permille(625, 625), 1_000);
        assert!(!is_full_charge_permille(999));
        assert!(is_full_charge_permille(1_000));
        assert_eq!(scale_charged_damage(10, 0), 2);
        assert_eq!(scale_charged_damage(10, 500), 4);
        assert_eq!(scale_charged_damage(10, 1_000), 10);
    }

    #[test]
    fn axe_breaks_shield_for_5s_and_disables_subsequent_blocks() {
        let broken = resolve_shield_hit_with_break(0.0, 0.0, -2.0, 10, true, 100, 0, 1_000, true);
        assert!(broken.blocked && broken.shield_broken);
        assert_eq!(broken.disabled_until_ms, 6_000);

        let bypassed = resolve_shield_hit_with_break(
            0.0,
            0.0,
            -2.0,
            10,
            true,
            90,
            broken.disabled_until_ms,
            5_999,
            false,
        );
        assert!(!bypassed.blocked && bypassed.damage == 10);

        let recovered = resolve_shield_hit_with_break(
            0.0,
            0.0,
            -2.0,
            10,
            true,
            90,
            broken.disabled_until_ms,
            6_000,
            false,
        );
        assert!(recovered.blocked && !recovered.shield_broken && recovered.damage == 3);
    }

    #[test]
    fn sweep_hits_nearby_sorted_targets_and_excludes_primary() {
        let primary = [0, 64_000, 0];
        let cands = [
            (1, [0, 64_000, 0]),
            (5, [1_000, 64_000, 0]),
            (2, [2_500, 64_000, 0]),
            (3, [4_000, 64_000, 0]),
            (4, [0, 64_000, 1_500]),
        ];
        let out = sweep_hit_targets(1, primary, &cands, 2, 10, 400);
        assert_eq!(out, vec![(2, 4), (4, 4)]);
    }

    #[test]
    fn sweep_rejects_extreme_coords_without_overflow_or_wrap() {
        let primary = [Coord::MIN, 64_000, 0];
        let cands = [
            (2, [Coord::MAX, 64_000, 6_074_001_000]),
            (3, [Coord::MAX, 64_000, Coord::MIN]),
            (4, [Coord::MIN + 2_500, 64_000, 0]),
        ];
        let out = sweep_hit_targets(1, primary, &cands, 3, 10, 400);
        assert_eq!(out, vec![(4, 4)]);
    }
}
