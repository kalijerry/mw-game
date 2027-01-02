//! 服务端战斗宿主：规则全在共享的 `mw_mod_combat::host`（与单机同一份），这里只做接线。
//!
//! - 状态：[`CombatServer`] 持有 [`CombatHost`]，独占 `combat_state` 域，与单机同名同字节。
//! - 生物：敌怪是生物台账里的 `base:mob_wanderer` 个体，经现有生物通道发布，在线客户端不需要新协议。
//! - 推进：模拟线程每刻调 [`step`]，按世界毫秒时钟刷怪、追击，并记下对玩家的命中。
//! - 攻击：新增的 `Attack` 命令经 [`attack`] 核对触达，用手持物伤害结算，击倒后移除生物并给骨头。
//! - 玩家伤害：本模块不改体征，只把命中放进 [`CombatServer::take_hits`] 的队列，由玩家体征接线消费。
//! - 与单机不同：击倒的骨头直接入包（与服务端其他方块掉落一致），放不下就丢；
//!   光照按“头顶有无遮挡”和附近发光方块估算，没有单机的逐格传播；多名玩家时，
//!   刷怪对象按序号轮流，追击取最近的玩家。

pub(in crate::authority) mod arrows;
mod arrows_stuck;
pub(in crate::authority) mod attack;
mod attack_hound;
mod attack_sweep;
mod blasted;
mod ground;
pub(in crate::authority) mod hound;
mod open;
mod reach;
mod shields;
mod sites;
mod step;
mod suffocate;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_arrows;
#[cfg(test)]
mod tests_despawn;
#[cfg(test)]
mod tests_knockback;
#[cfg(test)]
mod tests_lag;
#[cfg(test)]
mod tests_multiplayer;
#[cfg(test)]
mod tests_retaliate;
#[cfg(test)]
mod tests_shields;
#[cfg(test)]
mod tests_sites;
#[cfg(test)]
mod tests_suffocate;
#[cfg(test)]
mod tests_summoned;
#[cfg(test)]
mod tests_wear;
mod trail;
mod wear;

use crate::authority::block_table::WalkDefs;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_mod_combat::host::{CombatHost, COMBAT_STATE_DOMAIN, MOB_KINDS};
use mw_runtime::StateStore;
use mw_sandbox::opening::{REVIVE_CLEAR_BLOCKS, REVIVE_SHELTER_MS};
use mw_session::PlayerId;
use mw_world::environment::WeatherRegistry;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

pub(in crate::authority) use open::{open_with_hulls, prepare_hulls};
pub(in crate::authority) use step::MobHit;

/// 清单里的战斗包标识，对应 `mw_mod_combat::MANIFEST`。
const COMBAT_PACK: &str = mw_mod_combat::MANIFEST.id;
/// 待消费的命中队列上限，超出时丢最旧的。
const MAX_PENDING_HITS: usize = 256;

/// 战斗宿主与它需要的时间读数。
pub(in crate::authority) struct CombatServer {
    host: CombatHost,
    /// 生物最近的位置，近战核对触达时回看。
    trail: trail::Trail,
    last_ms: u64,
    hits: VecDeque<MobHit>,
    flags: Vec<ground::Flags>,
    hulls: Arc<WalkDefs>,
    weather: WeatherRegistry,
    /// 免于索敌和追击的玩家。和平时涵盖所有人，其他难度仅包含创造玩家。
    passive: BTreeSet<PlayerId>,
    /// 地面设施的扫描状态与待落地的路障损毁。
    sites: sites::SiteScan,
    /// 工作犬的主人。
    owners: hound::Owners,
    /// 待单独告诉某名玩家的话。
    told: Vec<(PlayerId, String)>,
}

impl CombatServer {
    /// 不带生物台账的空战斗宿主，只给体征接线的测试注入命中用。
    #[cfg(test)]
    pub(in crate::authority) fn bare() -> Self {
        Self {
            host: CombatHost::new(1),
            trail: Default::default(),
            last_ms: 0,
            hits: VecDeque::new(),
            flags: Vec::new(),
            hulls: Arc::new(WalkDefs::with_capacity(0)),
            weather: WeatherRegistry::new(),
            passive: BTreeSet::new(),
            sites: sites::SiteScan::new(&[]),
            owners: Default::default(),
            told: Vec::new(),
        }
    }

    /// 玩家死后复活：清掉复活点周围的敌怪，一段时间内也不盯他。
    pub(in crate::authority) fn player_revived(
        &mut self,
        now: u64,
        player: PlayerId,
        feet: [f64; 3],
        wildlife: &mut Wildlife,
    ) {
        wildlife.clear_around(&MOB_KINDS, feet, f64::from(REVIVE_CLEAR_BLOCKS));
        self.host.sync_gone(now, &wildlife.live_ids());
        self.host.player_revived(now, player.0, REVIVE_SHELTER_MS);
    }

    /// 写 `combat_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(COMBAT_STATE_DOMAIN, &self.host.save())?;
        hound::save(&self.owners, store)?;
        Ok(())
    }

    /// 取走自上次以来敌怪对玩家的命中，按发生顺序。玩家体征接线消费它并扣血。
    pub(in crate::authority) fn take_hits(&mut self) -> Vec<MobHit> {
        self.hits.drain(..).collect()
    }

    pub(in crate::authority) fn push_hit(&mut self, hit: MobHit) {
        if self.hits.len() == MAX_PENDING_HITS {
            self.hits.pop_front();
        }
        self.hits.push_back(hit);
    }

    pub(in crate::authority) fn is_dormant(&self) -> bool {
        self.hits.is_empty() && self.told.is_empty()
    }

    pub(in crate::authority) fn skip_dormant_to(&mut self, now_ms: u64) {
        self.last_ms = self.last_ms.max(now_ms);
    }
}

pub(super) fn despawn_far(
    host: &mut CombatHost,
    wildlife: &mut Wildlife,
    now: u64,
    player_positions: &[[i64; 3]],
) {
    let candidates: Vec<mw_mod_combat::host::MobCandidate> = wildlife
        .active_records_of_any(&MOB_KINDS)
        .into_iter()
        .map(|r| mw_mod_combat::host::MobCandidate {
            id: r.id,
            pose: r.pose,
            residency: r.residency,
        })
        .collect();
    let far = host.step_despawn(now, &candidates, player_positions);
    if !far.is_empty() {
        for id in far {
            wildlife.despawn(id);
        }
        host.sync_gone(now, &wildlife.live_ids());
    }
}

impl crate::authority::state::AuthorityState {
    /// `/summon` 生成工作犬后立即登记进战斗宿主，喂食与生存攻击不必等下一拍。
    pub(in crate::authority) fn track_summoned(&mut self, kind: &str, id: u64) {
        if kind != mw_mod_combat::host::HOUND_KIND || !self.route.cur_dim.is_main() {
            return;
        }
        let now = self.world.now_ms();
        if let Some(combat) = self.combat.as_mut() {
            combat.host.track_hound(now, id);
        }
    }
}

impl crate::authority::state::AuthorityState {
    /// 给玩家记一次挥击，和打敌怪共用节拍；没有战斗宿主时返回 `false`。
    pub(in crate::authority) fn claim_swing(&mut self, player: PlayerId) -> bool {
        let now = self.world.now_ms();
        let Some(combat) = self.combat.as_mut() else {
            return false;
        };
        combat.host.claim_attack_slot(now, player.0, 0);
        true
    }
}

/// 调试器记录要的两个数。
impl crate::authority::state::AuthorityState {
    /// 敌怪或工作犬此刻的脚底位置。
    pub(in crate::authority) fn actor_feet(&self, id: u64) -> Option<[f64; 3]> {
        use mw_mod_combat::host::{HOUND_KIND, MOB_KINDS};
        let kinds = [&MOB_KINDS[..], &[HOUND_KIND]].concat();
        let pose = self.wildlife.active_of_any(&kinds).into_iter();
        let (_, pose) = pose.into_iter().find(|&(found, _)| found == id)?;
        Some(pose.pos_mm.map(|v| v as f64 / 1_000.0))
    }

    /// 离下次能出手还差多少毫秒，没打过或已经够了是 0。
    pub(in crate::authority) fn attack_cooldown_left(&self, player: PlayerId) -> Option<u32> {
        use mw_mod_combat::host::{ATTACK_JITTER_MS, PLAYER_ATTACK_COOLDOWN_MS};
        let since = self
            .combat
            .as_ref()?
            .host
            .since_player_attack(self.world.now_ms(), player.0);
        let need = PLAYER_ATTACK_COOLDOWN_MS - ATTACK_JITTER_MS;
        Some(since.map_or(0, |s| need.saturating_sub(s)) as u32)
    }

    /// 供调试器只读查询一只敌怪的生命、剩余出手冷却和当前目标。
    pub(in crate::authority) fn combat_mob_status(
        &self,
        now_ms: u64,
        id: u64,
    ) -> Option<(u32, u32, u32, Option<String>)> {
        let combat = self.combat.as_ref()?;
        let rec = self.wildlife.actor_record(id)?;
        let targets: Vec<_> = self
            .online_feet()
            .into_iter()
            .filter(|(pid, _)| self.route.dims.current(*pid).dim == self.route.cur_dim)
            .filter(|(pid, _)| !combat.passive.contains(pid))
            .map(|(pid, feet)| mw_mod_combat::host::Target {
                key: pid.0,
                pos_mm: [(feet[0] * 1000.0) as i64, (feet[2] * 1000.0) as i64],
                eye_y_mm: ((feet[1] + 1.62) * 1000.0) as i64,
            })
            .collect();
        let st = combat.host.mob_status(now_ms, id, rec.pose, &targets)?;
        Some((st.hp, st.max_hp, st.cooldown_left_ms, st.target))
    }
}
