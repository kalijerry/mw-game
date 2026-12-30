//! 敌怪命中进玩家体征：战斗宿主只记录命中，这里按游戏时间把它们变成伤害。
//!
//! 每刻的体征推进（`life_tick`）先取走战斗队列里的全部命中，丢掉不在线玩家的，其余按 `at_ms`
//! 稳定排序后按玩家分组；一名玩家的命中夹在体征格与格之间依次受伤：结束于某格末的命中先扣血，
//! 再推进这一格。所以同一串命中无论宿主每刻走多大步长，体征的先后顺序都相同。
//! 同一格内时间不流逝，所以同一名玩家同一格里后到的命中落在上一击的 500 ms 无敌时间内被体征域吸收
//! （敌怪自身每秒只出一手，同一只不会触发）。
//! 每次受伤走 [`AuthorityState::hurt`]（伤害来源取敌怪编号）：先落交接日志再提交，致死时遗物同批办完，
//! 崩溃重放还原同一状态。已死亡的玩家与创造模式玩家（体征域免伤）的命中被丢弃，不进日志。

use super::combat::MobHit;
use super::death_commit::HurtImpact;
use super::state::AuthorityState;
use mw_mod_vitals::DamageSource;
use mw_session::PlayerId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

impl AuthorityState {
    /// 同时排空各维度的战斗包队列、底座主线队列和纯底座生态敌怪队列。
    pub(super) fn take_all_mob_hits(&mut self) -> Vec<MobHit> {
        let mut hits = self.take_mob_hits();
        hits.extend(super::mainline::take_hits(self));
        hits.extend(self.take_base_ecology_hits());
        hits
    }

    /// 取走全部待处理的命中，只留在线玩家的，按玩家分组、组内按 `at_ms` 升序（同刻保持发生顺序）。
    pub(super) fn collect_mob_hits(
        &mut self,
        online: &BTreeSet<u64>,
    ) -> BTreeMap<u64, VecDeque<MobHit>> {
        let mut hits = self.take_all_mob_hits();
        if self.server.srv_world.peaceful() {
            return BTreeMap::new();
        }
        hits.sort_by_key(|h| h.at_ms);
        let mut by_player: BTreeMap<u64, VecDeque<MobHit>> = BTreeMap::new();
        for hit in hits.into_iter().filter(|h| online.contains(&h.player.0)) {
            by_player.entry(hit.player.0).or_default().push_back(hit);
        }
        by_player
    }

    /// 依次办完队首 `at_ms < before` 的命中（`None` 为全部）。
    pub(super) fn apply_mob_hits(
        &mut self,
        player: u64,
        queue: &mut VecDeque<MobHit>,
        before: Option<u64>,
    ) {
        while let Some(hit) = queue.front().copied() {
            if before.is_some_and(|limit| hit.at_ms >= limit) {
                break;
            }
            queue.pop_front();
            self.apply_mob_hit(PlayerId(player), hit);
        }
    }

    fn apply_mob_hit(&mut self, player: PlayerId, hit: MobHit) {
        let alive = self.life.vitals.rec(player.0).is_some_and(|r| !r.is_dead());
        if !alive || hit.damage == 0 {
            return;
        }
        let now_ms = self.world.now_ms().max(hit.at_ms);
        let scaled_dmg = self
            .server
            .srv_world
            .difficulty_profile()
            .scale_mob_damage(hit.damage);
        if scaled_dmg == 0 {
            return;
        }
        let damage =
            self.combat_shield_block(player, scaled_dmg, Some(hit.attacker_pos_mm), now_ms);
        if damage == 0 {
            return;
        }
        let suspended = self.suspended_armor(player);
        let knockback_mm_s = self
            .players
            .state
            .core(player.0)
            .map_or(hit.knockback_mm_s, |core| {
                core.active()
                    .armor_stats_enchanted(self.players.registry(), suspended)
                    .reduce_knockback_mm_s(hit.knockback_mm_s)
            });
        let cause = DamageSource::Mob(u32::try_from(hit.mob).unwrap_or(u32::MAX));
        let impact = HurtImpact {
            knockback_mm_s,
            from_mm: Some(hit.attacker_pos_mm),
        };
        // 在受击玩家所在的维度结算，倒下时遗物落在他脚下那个世界。
        let dim = self.route.dims.current(player).dim;
        let done = self
            .in_dim(&dim, |st| {
                st.hurt_with_impact(player, damage, cause, impact)
            })
            .and_then(|done| done);
        if let Err(e) = done {
            // 例如死亡处的区块未加载：这一击办不成，不拖垮整个模拟刻。
            eprintln!("mw-network: mob hit on player {} skipped: {e:#}", player.0);
        }
    }
}
