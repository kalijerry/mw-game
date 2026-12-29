//! 权威近战扩展：武器规格/铭刻伤害加成、满蓄力剑类横扫与暴击判定辅助。

use crate::authority::combat::base_combat::{
    apply_fall_crit, attack_charge_permille, is_full_charge_permille, sweep_hit_targets,
    DEFAULT_SWEEP_TARGETS,
};
use mw_coord::Coord;
use mw_items::enchant::{sweep_damage_permille, WeaponEnchantMod};
use mw_items::WeaponSpec;
use mw_mod_combat::host::{CombatHost, Strike, PLAYER_ATTACK_COOLDOWN_MS};
use mw_runtime::ActorPose;

/// 合并饮食近战加成、武器词条增伤与下落暴击（纯整数，向上取整语义与 `Swing` 一致）。
pub(super) fn effective_bonus_percent(
    diet_bonus_percent: u32,
    weapon_ench: &WeaponEnchantMod,
    fall_crit: bool,
) -> u32 {
    let mut mult = 100u64.saturating_add(u64::from(diet_bonus_percent));
    let ench_mult = 1_000i64
        .saturating_add(i64::from(weapon_ench.damage_bonus_permille))
        .max(100) as u64;
    mult = (mult * ench_mult + 500) / 1_000;
    if fall_crit {
        mult = u64::from(apply_fall_crit(mult.min(u64::from(u32::MAX)) as u32, true));
    }
    mult.saturating_sub(100).min(u64::from(u32::MAX)) as u32
}

/// 单只被横扫击倒的敌怪记录。
pub(super) struct SweepKill {
    /// 敌怪编号。
    pub(super) id: u64,
    /// 基础战利品数量。
    pub(super) loot: u32,
    /// 精英词缀数量。
    pub(super) affixes: u32,
    /// 击倒位置（毫米）。
    pub(super) pos_mm: [Coord; 3],
}

/// 满蓄力横扫结果。
pub(super) struct SweepOutcome {
    /// 被横扫击倒的敌怪列表。
    pub(super) killed: Vec<SweepKill>,
    /// 仅受伤未击倒的敌怪编号。
    pub(super) hurt: Vec<u64>,
}

/// 若手持支持横扫的武器且达到满蓄力，对主目标周围 2.5 格内敌怪结算横扫群伤。
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_full_charge_sweep(
    draft: &mut CombatHost,
    now_ms: u64,
    since_last_ms: Option<u64>,
    weapon_spec: Option<WeaponSpec>,
    weapon_ench: &WeaponEnchantMod,
    primary_id: u64,
    primary_pose: &ActorPose,
    nearby_mobs: &[(u64, ActorPose)],
) -> SweepOutcome {
    let Some(spec) = weapon_spec.filter(|w| w.sweep) else {
        return SweepOutcome {
            killed: Vec::new(),
            hurt: Vec::new(),
        };
    };
    let cd = spec
        .attack_cooldown_ms
        .max(PLAYER_ATTACK_COOLDOWN_MS as u32);
    let charge = attack_charge_permille(since_last_ms.unwrap_or(u64::from(cd)), cd);
    if !is_full_charge_permille(charge) {
        return SweepOutcome {
            killed: Vec::new(),
            hurt: Vec::new(),
        };
    }
    let max_targets = if weapon_ench.sweep_targets > 0 {
        weapon_ench.sweep_targets
    } else {
        DEFAULT_SWEEP_TARGETS
    };
    let permille = sweep_damage_permille(weapon_ench.sweep_permille);
    let cands: Vec<(u64, [Coord; 3])> = nearby_mobs.iter().map(|&(id, p)| (id, p.pos_mm)).collect();
    let targets = sweep_hit_targets(
        primary_id,
        primary_pose.pos_mm,
        &cands,
        max_targets,
        spec.base_damage,
        permille,
    );
    let mut killed = Vec::new();
    let mut hurt = Vec::new();
    for (tid, dmg) in targets {
        let Some((_, tpose)) = nearby_mobs.iter().find(|&&(id, _)| id == tid) else {
            continue;
        };
        match draft.hurt(now_ms, tid, tpose, dmg) {
            Strike::Killed { loot, affixes, .. } => killed.push(SweepKill {
                id: tid,
                loot,
                affixes,
                pos_mm: tpose.pos_mm,
            }),
            Strike::Hit => hurt.push(tid),
            Strike::Void | Strike::Immune => {}
        }
    }
    SweepOutcome { killed, hurt }
}
