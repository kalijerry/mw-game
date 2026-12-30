//! 背包升级里按游戏时间结算的两样：自动喂食和满九压缩。每个体征格跑一次，
//! 选食与压缩沿用物品规则，这里串接权威饮食和背包的提交。

use super::super::handoff::Ledger;
use super::super::state::AuthorityState;
use anyhow::Result;
use mw_actions::life::LifeAction;
use mw_items::pack_upgrades::UpgradeKind;
use mw_items::survival_qol::{plan_auto_feed, FeedCooldown, FeedPolicy, FeedSource};
use mw_journal::Handoff;
use mw_mod_player::{Mode, Op};
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 死亡中和创造模式的玩家不喂也不压。
    pub(super) fn tick_pack(&mut self, player: PlayerId, now: u64, step_at_ms: u64) -> Result<()> {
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
        if let Some(source) = self.pack_meal(player, step_at_ms) {
            self.eat_at(player, LifeAction::AutoFeed { source }, step_at_ms)?;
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

    /// 按体征格末时间检查已提交的上次进食，再用背包升级的筛选与评分选格。
    fn pack_meal(&self, player: PlayerId, step_at_ms: u64) -> Option<FeedSource> {
        let inv = self.players.state.core(player.0)?.active();
        let diet = self.life.diets.get(player.0)?;
        let max = diet.level().preset().bar_max?;
        let missing = u32::from(max).saturating_sub(u32::from(diet.bar()));
        let reg = self.players.registry();
        let policy = FeedPolicy::default();
        let interval_ms = u32::try_from(policy.cooldown_ms).ok()?;
        if !self
            .life
            .diets
            .can_eat_at(player.0, step_at_ms, interval_ms)
        {
            return None;
        }
        // 上次进食时刻由饮食宿主持有，选食器无需另存冷却。
        let meal = plan_auto_feed(inv, reg, missing, step_at_ms, &FeedCooldown::new(), &policy)?;
        let eat_ms = self.life.diets.food_eat_ms(&reg.get(meal.stack.item).key);
        self.life
            .diets
            .can_eat_at(player.0, step_at_ms, eat_ms)
            .then_some(meal.source)
    }
}
