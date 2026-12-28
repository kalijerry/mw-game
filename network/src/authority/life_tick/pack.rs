//! 背包升级里按游戏时间结算的两样：自动喂食和满九压缩。每个体征格跑一次，
//! 规则在 `mw_items::pack_upgrades`，这里只核对、落日志和提交。

use super::super::handoff::Ledger;
use super::super::state::AuthorityState;
use anyhow::Result;
use mw_items::pack_upgrades::UpgradeKind;
use mw_journal::Handoff;
use mw_mod_player::{Mode, Op};
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 死亡中和创造模式的玩家不喂也不压。
    pub(super) fn tick_pack(&mut self, player: PlayerId, now: u64) -> Result<()> {
        if self.life.vitals.rec(player.0).is_none_or(|r| r.is_dead()) {
            return Ok(());
        }
        let Some(core) = self.players.state.core(player.0) else {
            return Ok(());
        };
        if core.mode == Mode::Creative || core.active().back.get(0).is_none() {
            return Ok(());
        }
        let reg = self.players.registry();
        let compacts = core.active().upgrade(reg, UpgradeKind::Compact).is_some();
        if let Some(slot) = self.pack_meal(player) {
            self.eat_slot(player, slot, now)?;
        }
        if compacts {
            let stage = self.players.plan(player, Op::PackCompact, None)?;
            if !Stage::is_empty(&stage) {
                let parts = self.player_part(player, &stage).into_iter().collect();
                let who = (player, OpId(0), now, Digest(0));
                self.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
                let at = self.world.now_ms();
                self.players.commit_stage(stage, at);
            }
        }
        Ok(())
    }

    /// 自动喂食该吃的那一格，编号同 `LifeAction::Eat`。
    fn pack_meal(&self, player: PlayerId) -> Option<u16> {
        let inv = self.players.state.core(player.0)?.active();
        let diet = self.life.diets.get(player.0)?;
        let max = diet.level().preset().bar_max?;
        let missing = u32::from(max).saturating_sub(u32::from(diet.bar()));
        let meal = inv.feed_choice(self.players.registry(), missing)?;
        let is_meal = |s: &Option<mw_items::ItemStack>| *s == Some(meal);
        match inv.pack.slots().iter().position(is_meal) {
            Some(i) => u16::try_from(inv.inv.len() + i).ok(),
            None => inv.inv.slots().iter().position(is_meal).map(|i| i as u16),
        }
    }
}
