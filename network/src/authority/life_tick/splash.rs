//! 喷洒药剂：喝的人吃下去之后，身边的队友一起受益。队友不扣物品，药效走各自的饮食域。

use super::super::handoff::Ledger;
use super::super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_mod_diet::{DietDomain, DietStage, Intent, Op};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 这条进食命令要喝的喷洒药剂；别的食物和命令为 `None`。要在扣物品前问。
    pub(in crate::authority) fn splash_in(&self, player: PlayerId, slot: u16) -> Option<String> {
        let inv = &self.players.state.core(player.0)?.survival.inv;
        let item = inv.get(usize::from(slot))?.item;
        let key = &self.players.state.registry().get(item).key;
        mw_mod_diet::is_splash(key).then(|| key.clone())
    }

    /// 站位：走过路的用校验过的位姿，刚入场的用记下的落点。
    fn splash_feet(&self, id: PlayerId) -> Option<[f64; 3]> {
        self.player_feet(id)
            .or_else(|| self.players.state.core(id.0).map(|c| c.pose.pos))
    }

    /// 把药效分给喷洒范围内的其他玩家。创造模式的队友跳过。
    pub(in crate::authority) fn splash_share(
        &mut self,
        from: PlayerId,
        key: &str,
        now: u64,
    ) -> Result<()> {
        let Some(at) = self.splash_feet(from) else {
            return Ok(());
        };
        let reach = f64::from(mw_mod_diet::SPLASH_RADIUS);
        let others: Vec<PlayerId> = self
            .online_players()
            .into_iter()
            .map(PlayerId)
            .filter(|&p| p != from && !self.creative(p))
            .filter(|&p| {
                self.splash_feet(p)
                    .is_some_and(|f| (0..3).all(|i| (f[i] - at[i]).abs() <= reach))
            })
            .collect();
        for player in others {
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op: Op::Eat {
                    food: ResKey::new(key.to_owned(), Vec::new()),
                },
            };
            let view = self.life.diets.view(player.0, false);
            let checked =
                DietDomain::check(&view, &intent).map_err(|r| anyhow!("splash: {r:?}"))?;
            let mut diet = DietStage::default();
            DietDomain::apply(&view, &mut diet, &checked.plan)
                .map_err(|r| anyhow!("splash: {r:?}"))?;
            let parts: Vec<_> = self.life.diets.part(player.0, &diet).into_iter().collect();
            let who = (player, OpId(0), now, Digest(0));
            self.log_parts(Ledger::Server, who, mw_journal::Handoff::None, parts, &[])?;
            let at = self.world.now_ms();
            self.life.diets.commit(diet, at);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
