//! 敌怪挨炸：与单机同一条伤害与击退规则，倒下的从生物台账移除并把战利品留在原地。

use super::suffocate::spoils_of;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_combat::host::{Strike, MOB_KINDS};

impl AuthorityState {
    /// `feet` 周围 `radius` 格内的敌怪：编号、从 `feet` 指向它的水平方向（毫米）、距离（格）。
    pub(in crate::authority) fn hostiles_near(
        &self,
        feet: [f64; 3],
        radius: f64,
    ) -> Vec<(u64, [i32; 3], f64)> {
        let near = self.wildlife.active_of_any(&MOB_KINDS).into_iter();
        near.filter_map(|(id, pose)| {
            let gap: [f64; 3] = std::array::from_fn(|k| pose.pos_mm[k] as f64 / 1_000.0 - feet[k]);
            let far = gap.iter().map(|v| v * v).sum::<f64>().sqrt();
            let push = [(gap[0] * 1_000.0) as i32, 0, (gap[2] * 1_000.0) as i32];
            (far <= radius).then_some((id, push, far))
        })
        .collect()
    }

    /// `struck` 是这一步挨到冲击波的生物、伤害点数、推开方向与强度；不是敌怪的不受影响。
    pub(in crate::authority) fn blast_mobs(
        &mut self,
        struck: &[(u64, u32, [i32; 3], u16)],
    ) -> Result<()> {
        let now = self.world.now_ms();
        for &(id, damage, push, force) in struck {
            let Some(rec) = self.wildlife.actor_record(id) else {
                continue;
            };
            let hostile = MOB_KINDS.iter().any(|k| self.wildlife.is_kind(id, k));
            if !hostile {
                continue;
            }
            let (killed, pushed) = {
                let Some(combat) = self.combat.as_mut() else {
                    continue;
                };
                let killed = if damage > 0 {
                    match combat.host.hurt(now, id, &rec.pose, damage) {
                        Strike::Killed { loot, .. } => Some(loot),
                        _ => None,
                    }
                } else {
                    None
                };
                let pushed = if killed.is_none() && force > 0 {
                    combat
                        .host
                        .apply_blast_impulse(now, id, &rec.pose, push, force)
                } else {
                    None
                };
                (killed, pushed)
            };
            if let Some(loot) = killed {
                let spoils = spoils_of(&self.wildlife, id, loot);
                self.wildlife.kill(id);
                self.land_mob_spoils(vec![(rec.pose.pos_mm, spoils)])?;
            } else {
                if damage > 0 {
                    self.wildlife.mark_hurt(id);
                }
                if let Some(pose) = pushed {
                    self.wildlife.set_pose(id, pose);
                }
            }
        }
        Ok(())
    }
}
