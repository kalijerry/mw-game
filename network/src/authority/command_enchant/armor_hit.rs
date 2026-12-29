//! 受击时的护甲铭刻：反震护盾推开身边敌怪，荆棘甲壳反伤出手的那只，两件齐了再带一道震荡伤害。

use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_items::enchant::{thorn_shock_pulse_damage, THORN_SHOCK_RADIUS};
use mw_mod_player::{Mode, PlayerStage};
use mw_mod_vitals::DamageSource;
use mw_session::{Digest, OpId, PlayerId};

/// 荆棘甲壳只回敬近战：出手的敌怪最远离这么多格。
const MELEE_REACH: f64 = 4.0;
/// 反震脉冲的强度，口径同爆炸击退（除以 6 是米每秒）。
const SHOCK_FORCE: u16 = 36;

impl AuthorityState {
    /// 一次吃护甲的伤害办完后调用，`raw` 是减伤前的点数。伤害已经落账，这里出错只打日志。
    pub(in crate::authority) fn armor_retaliate(
        &mut self,
        player: PlayerId,
        raw: u32,
        cause: DamageSource,
    ) {
        if let Err(e) = self.try_retaliate(player, raw, cause) {
            eprintln!(
                "mw-network: armor enchant on player {} skipped: {e:#}",
                player.0
            );
        }
    }

    fn try_retaliate(&mut self, player: PlayerId, raw: u32, cause: DamageSource) -> Result<()> {
        let alive = self.life.vitals.rec(player.0).is_some_and(|r| !r.is_dead());
        if raw == 0 || cause.bypasses_armor() || !alive {
            return Ok(());
        }
        let Some(core) = self.players.state.core(player.0) else {
            return Ok(());
        };
        if !matches!(core.mode, Mode::Survival | Mode::Adventure) {
            return Ok(());
        }
        // 刚入场还没走过一步的人没有实时位置，用账上的。
        let feet = self.player_feet(player).unwrap_or(core.pose.pos);
        let worn = self.suspended_armor(player);
        let ench = core
            .active()
            .armor_enchant_summary(self.players.registry(), worn);
        let now = self.world.now_ms();
        let rt = self.life.armor_ench.runtime.entry(player.0).or_default();
        let attacker = match cause {
            DamageSource::Mob(id) if ench.thorn_damage > 0 => Some(id),
            _ => None,
        };
        let thorn = attacker.filter(|_| rt.try_trigger_thorn(now));
        let shock = rt.try_trigger_shock(now, ench.shock_cooldown_ms);
        if thorn.is_none() && !shock {
            return Ok(());
        }
        let pulse = if shock && ench.thorn_shock {
            thorn_shock_pulse_damage(raw)
        } else {
            0
        };
        let mut pricked = false;
        let mut struck = Vec::new();
        for (id, push, far) in self.hostiles_near(feet, MELEE_REACH) {
            let pushed = shock && far <= f64::from(THORN_SHOCK_RADIUS);
            let mut damage = if pushed { pulse } else { 0 };
            if thorn.is_some_and(|t| u64::from(t) == id) {
                damage += u32::from(ench.thorn_damage);
                pricked = true;
            }
            if pushed || damage > 0 {
                struck.push((id, damage, push, if pushed { SHOCK_FORCE } else { 0 }));
            }
        }
        self.blast_mobs(&struck)?;
        if pricked {
            self.wear_for_thorn(player, now)?;
        }
        Ok(())
    }

    /// 荆棘甲壳出手一次多磨一点护甲。
    fn wear_for_thorn(&mut self, player: PlayerId, now: u64) -> Result<()> {
        let mut stage = PlayerStage::default();
        crate::authority::death_armor::apply_armor_wear(self, player, 1, &mut stage)?;
        let parts: Vec<_> = self.player_part(player, &stage).into_iter().collect();
        if parts.is_empty() {
            return Ok(());
        }
        let who = (player, OpId(0), now, Digest(0));
        self.log_parts(Ledger::Server, who, mw_journal::Handoff::None, parts, &[])?;
        self.players.commit_stage(stage, now);
        Ok(())
    }
}
