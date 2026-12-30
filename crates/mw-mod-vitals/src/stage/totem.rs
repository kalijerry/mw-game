//! 在致死命中的暂存记录中结算图腾保护，沿用体征差量的落盘格式。

use super::VitalsStage;
use crate::{DamageSource, Hit, StatusKind, TotemHand, VitalsRec};
use mw_vitals::tactical_totem::try_trigger_totem;

impl VitalsStage {
    /// 用手持图腾保护替换一次暂存的致死命中，返回应在同次提交中扣除图腾的手槽。
    pub fn protect_lethal_hit(
        &mut self,
        player: u64,
        before: &VitalsRec,
        hit: Hit,
        (main, off): (bool, bool),
    ) -> Option<TotemHand> {
        let rec = self.recs.get_mut(&player)?;
        if before.is_dead() || !rec.is_dead() || !hit.died {
            return None;
        }
        let allowed = !matches!(hit.source, DamageSource::Command | DamageSource::Void);
        // 致死命中的实际扣血量即命中前剩余生命，推进中可能已先扣血或回血。
        let outcome = try_trigger_totem(hit.amount, hit.amount, main, off, allowed)?;
        rec.snap.health = outcome.revive_hp;
        rec.snap.dead = false;
        rec.death_seq = before.death_seq;
        rec.relic_done = before.relic_done;
        if outcome.clear_negative_statuses {
            rec.snap.effects.clear_negative();
            rec.snap.burning_ms = 0;
            rec.snap.freeze_ms = 0;
            rec.snap.freeze_tick_ms = 0;
        }
        for buff in outcome.buffs {
            let kind = match buff.id {
                "regeneration" => StatusKind::Regeneration,
                "absorption" => StatusKind::Absorption,
                "fire_resistance" => StatusKind::FireResist,
                _ => unreachable!("unknown totem effect"),
            };
            rec.snap
                .effects
                .apply(kind, buff.amplifier - 1, buff.duration_ms);
        }
        Some(outcome.consumed_hand)
    }
}
