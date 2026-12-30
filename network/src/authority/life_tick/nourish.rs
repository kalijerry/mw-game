//! 联机滋养护符：按游戏时间结算体征时，饿过半的佩戴者由服务端替他吃背包里第一样吃得下的东西。
//! 冷却与单机同一套（`mw_packs::NourishCharm`），不落盘；药剂不顶饱，不替他喝。

use super::super::handoff::Ledger;
use super::super::state::AuthorityState;
use anyhow::Result;
use mw_actions::life::LifeAction;
use mw_journal::Handoff;
use mw_mod_player::Mode;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 经过 `dt_ms` 游戏毫秒；该进食就吃一件，没戴护符或没有吃得下的东西什么也不做。
    pub(super) fn tick_nourish(&mut self, player: PlayerId, dt_ms: u64, now: u64) -> Result<()> {
        let Some(slots) = self.nourish_food(player, dt_ms) else {
            return Ok(());
        };
        for slot in slots {
            if self.eat_at(player, LifeAction::Eat { slot }, now)? {
                break;
            }
        }
        Ok(())
    }

    /// 服务端替玩家进食，同时提交背包与饮食差量，正式提交后才记录进食时间。
    pub(super) fn eat_at(
        &mut self,
        player: PlayerId,
        action: LifeAction,
        meal_at_ms: u64,
    ) -> Result<bool> {
        let Ok(done) = self.run_views(player, OpId(0), action, &[], &[])? else {
            return Ok(false);
        };
        let (items, diet) = (done.stages.base.player, done.stages.diet);
        let mut parts = Vec::new();
        parts.extend(self.player_part(player, &items));
        parts.extend(self.life.diets.part(player.0, &diet));
        let at = self.world.now_ms();
        let who = (player, OpId(0), at, Digest(0));
        self.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
        self.players.commit_stage(items, at);
        self.life.diets.commit(diet, at);
        self.life.diets.mark_ate(player.0, meal_at_ms);
        Ok(true)
    }

    /// 护符到点时背包里能顶饱的格子。
    fn nourish_food(&mut self, player: PlayerId, dt_ms: u64) -> Option<Vec<u16>> {
        let core = self.players.state.core(player.0)?;
        let reg = self.players.registry();
        if core.mode == Mode::Creative || !core.active().loadout(reg).nourished() {
            self.life.vitals.nourish.remove(&player.0);
            return None;
        }
        let diet = self.life.diets.get(player.0)?;
        let (bar, max) = (diet.bar(), diet.level().preset().bar_max?);
        let inv = &core.active().inv;
        let food = (0..inv.len()).filter(|&i| {
            let item = inv.get(i).map(|h| reg.get(h.item));
            item.is_some_and(|d| d.food.as_ref().is_some_and(|f| f.satiety > 0))
        });
        let food: Vec<u16> = food.map(|i| i as u16).collect();
        let charm = self.life.vitals.nourish.entry(player.0).or_default();
        charm
            .due(dt_ms, u32::from(bar), u32::from(max))
            .then_some(food)
    }
}
