//! 敌怪只读检查快照：供调试器读取生命值、出手冷却与当前锁定的目标，不改动战斗状态。

use super::ai::Target;
use super::data::{
    ARCHER_COOLDOWN_MS, MOB_AGGRO_RADIUS_MM, MOB_ARCHER_KIND, MOB_ATTACK_COOLDOWN_MS,
};
use super::driver::CombatHost;
use mw_runtime::ActorPose;

/// 远程敌怪眼高（毫米），与 `ai.rs` 一致。
const ARCHER_EYE_MM: i64 = 1_500;

/// 调试器读取的一只敌怪当前状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobStatus {
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值。
    pub max_hp: u32,
    /// 距离下次可出手还剩多少毫秒（已就绪为 0）。
    pub cooldown_left_ms: u32,
    /// 当前索敌圈内最近的有效目标描述（例如 `p1`），没有则为 `None`。
    pub target: Option<String>,
}

impl CombatHost {
    /// 只读查询一只敌怪的生命、剩余攻击冷却与当前目标；不在战斗台账里则返回 `None`。
    pub fn mob_status(
        &self,
        now_ms: u64,
        id: u64,
        pose: ActorPose,
        targets: &[Target],
    ) -> Option<MobStatus> {
        let mob = self.view().enemies.get(&id)?;
        let cooldown_ms = if mob.kind == MOB_ARCHER_KIND {
            ARCHER_COOLDOWN_MS
        } else {
            MOB_ATTACK_COOLDOWN_MS
        };
        let ready_at = mob.last_attack_ms.saturating_add(cooldown_ms);
        let cooldown_left_ms = ready_at.saturating_sub(now_ms).min(u64::from(u32::MAX)) as u32;
        let rise_of = |eye_y: i64| (eye_y - pose.pos_mm[1] - ARCHER_EYE_MM).abs();
        let admitted = |key: u64| {
            if self.sheltered.get(&key).is_some_and(|&end| now_ms < end) {
                return false;
            }
            self.view()
                .later
                .protection_of(key)
                .is_none_or(|p| p.hostile_may_target(now_ms))
        };
        let target = targets
            .iter()
            .filter(|t| admitted(t.key))
            .map(|t| {
                let dx = t.pos_mm[0] - pose.pos_mm[0];
                let dz = t.pos_mm[1] - pose.pos_mm[2];
                (
                    dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz)),
                    t.key,
                    t.eye_y_mm,
                )
            })
            .filter(|&(d2, _, eye_y)| {
                d2 <= MOB_AGGRO_RADIUS_MM * MOB_AGGRO_RADIUS_MM
                    && rise_of(eye_y) <= MOB_AGGRO_RADIUS_MM
            })
            .min_by_key(|&(d2, key, _)| (d2, key))
            .map(|(_, key, _)| format!("p{key}"));
        Some(MobStatus {
            hp: mob.fighter.hp,
            max_hp: mob.fighter.max_hp,
            cooldown_left_ms,
            target,
        })
    }
}
