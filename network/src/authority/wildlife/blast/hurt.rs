//! 冲击波对在线玩家与敌怪的伤害，规则与单机相同。

use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_mod_actors::ActorsRead;
use mw_mod_vitals::DamageSource;

impl AuthorityState {
    /// 推进之后按玩家和敌怪所在格子的波强度结算一次伤害。
    pub(super) fn settle_blast(&mut self) -> Result<()> {
        let mut hurt = Vec::new();
        for (player, feet) in self.online_positions() {
            if self.dims.current(player).dim != self.cur_dim {
                continue;
            }
            let body = [feet[0], feet[1] + 0.9, feet[2]].map(|v| v.floor() as i32);
            let blast = &mut self.wildlife.blast;
            let seen = blast.players.entry(player.0).or_default();
            let hit = blast.state.expose(seen, body).map_or(0, |h| h.damage);
            if hit > 0 && self.vitals.rec(player.0).is_some_and(|r| !r.is_dead()) {
                hurt.push((player, hit));
            }
        }
        for (player, damage) in hurt {
            self.hurt(player, damage, DamageSource::Explosion)?;
        }
        let Wildlife { actors, blast, .. } = &mut self.wildlife;
        let mut struck = Vec::new();
        for rec in actors.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let seen = blast.actors.entry(rec.id).or_default();
            let hit = blast.state.expose(seen, at).map_or(0, |h| h.damage);
            if hit > 0 {
                struck.push((rec.id, hit));
            }
        }
        blast.state.close_round();
        self.blast_mobs(&struck)
    }
}
