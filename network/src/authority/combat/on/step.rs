//! 模拟线程每刻推进战斗：按世界毫秒时钟刷怪、追击，并记下敌怪对玩家的命中。

use super::ground::ServerGround;
use super::suffocate::{self, SuffocationSpoil};
use super::CombatServer;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::Wildlife;
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_mod_combat::host::{
    count_mobs_within_cap, sky_penalty, MobCandidate, Target, MAX_HOSTILE_MOBS, MOB_KINDS,
};
use mw_session::PlayerId;
use std::collections::BTreeSet;

/// 站立眼高，与单机玩家配置一致。
const EYE_HEIGHT: f64 = 1.62;

/// 敌怪对玩家的一次命中。伤害已按精英词缀与护甲结算，玩家体征接线按它扣血并施加击退。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct MobHit {
    /// 世界毫秒时钟上的命中时刻。
    pub at_ms: u64,
    /// 出手的敌怪编号，体征的伤害来源取它。
    pub mob: u64,
    /// 被打的玩家。
    pub player: PlayerId,
    /// 应扣的生命。
    pub damage: u32,
    /// 出手敌怪的脚位（毫米），供方向反馈使用。
    pub attacker_pos_mm: [Coord; 3],
    /// 未经护甲抗性衰减的基础击退初速度（毫米每秒）。
    pub knockback_mm_s: [i32; 3],
}

impl AuthorityState {
    /// 把战斗推进到世界时钟。没有接线或没有在线玩家时只更新时钟。
    pub(in crate::authority) fn step_combat(&mut self) -> Result<()> {
        if self.combat.is_none() {
            return Ok(());
        }
        let now = self.world.now_ms();
        let sim = self.sim_range();
        // 每个维度各推各的：别的维度与旁观模式的玩家不是这里的目标。
        let players: Vec<_> = self
            .online_targetable_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .collect();
        let peaceful = self.server.srv_world.peaceful();
        let passive: BTreeSet<PlayerId> = players
            .iter()
            .map(|&(id, _)| id)
            .filter(|id| {
                peaceful
                    || self
                        .players
                        .state
                        .core(id.0)
                        .is_some_and(|c| c.mode.has_flight())
            })
            .collect();
        let sites = self.factory.as_ref().and_then(|f| f.state().sites.as_ref());
        let mut quiet = sites.map_or_else(Vec::new, |s| mw_packs::quiet_zones(s.sim()));
        quiet.extend(super::sites::arena_quiet(self.route.cur_dim.as_str()));
        let Some(combat) = self.dim.combat.as_mut() else {
            return Ok(());
        };
        combat.passive = passive;
        combat.host.set_quiet_zones(quiet);
        let (_, snap) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let view = self.dim.wildlife.environment().view(&combat.weather);
        let dt = now.saturating_sub(combat.last_ms);
        let mut spoils = advance_in(
            combat,
            &mut self.dim.wildlife,
            snap,
            sky_penalty(view.sky_light_penalty, view.is_night),
            &players,
            now,
            BattleScope {
                sim: sim.as_ref(),
                peaceful,
            },
        );
        combat.trail.record(now, &self.dim.wildlife);
        let circuit = &self.dim.circuit;
        let signal = |c| circuit.level(c) > 0;
        let killed = combat.sync_and_settle(snap, &self.dim.chunk_revs, &players, &signal, now);
        let edits = combat.sites.take_broken();
        let mut seen_killed = BTreeSet::new();
        for (id, loot) in killed {
            if !seen_killed.insert(id) {
                continue;
            }
            if let Some(pos_mm) = self.wildlife.actor_record(id).map(|r| r.pose.pos_mm) {
                spoils.push((pos_mm, suffocate::spoils_of(&self.wildlife, id, loot)));
                self.wildlife.kill(id);
            }
        }
        self.land_mob_spoils(spoils)?;
        self.land_block_edits(edits);
        self.step_arrows(dt)?;
        let told = self.combat.as_mut().map(|c| std::mem::take(&mut c.told));
        for (player, text) in told.unwrap_or_default() {
            let _ = self.online.chat.tell(player, text);
        }
        Ok(())
    }

    /// 取走自上次以来敌怪对玩家的命中，按发生顺序。
    ///
    /// 这是战斗对玩家体征的唯一出口：战斗宿主只记录命中，不改体征。玩家体征与死亡的接线每刻
    /// 调用它，对每条命中按 `player` 与 `damage` 走自己的受伤流程（伤害来源取 `mob`）。
    /// 没有人消费时队列最多保留 256 条，超出丢最旧的。
    pub(in crate::authority) fn take_mob_hits(&mut self) -> Vec<MobHit> {
        self.combats_mut()
            .flat_map(CombatServer::take_hits)
            .collect()
    }
}

fn pose_in_sim(sim: Option<&mw_world::sim_range::SimRange>, pose: &mw_runtime::ActorPose) -> bool {
    sim.is_none_or(|range| {
        let c = pose.chunk();
        range.contains_arr([c.x, c.y, c.z])
    })
}

/// 战斗推进的本体：只依赖宿主给出的读数，便于不起整个服务端就测试。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn advance(
    combat: &mut CombatServer,
    wildlife: &mut Wildlife,
    terrain: &TerrainSnapshot,
    penalty: u8,
    players: &[(PlayerId, [f64; 3])],
    now: u64,
) {
    let _ = advance_in(
        combat,
        wildlife,
        terrain,
        penalty,
        players,
        now,
        BattleScope::default(),
    );
}

#[derive(Default)]
struct BattleScope<'a> {
    sim: Option<&'a mw_world::sim_range::SimRange>,
    peaceful: bool,
}

/// 带模拟距离过滤的战斗推进：超距敌怪保持可见并暂停追击、攻击与闲逛，仅在范围内刷怪与窒息。
fn advance_in(
    combat: &mut CombatServer,
    wildlife: &mut Wildlife,
    terrain: &TerrainSnapshot,
    penalty: u8,
    players: &[(PlayerId, [f64; 3])],
    now: u64,
    BattleScope { sim, peaceful }: BattleScope<'_>,
) -> Vec<SuffocationSpoil> {
    let dt = now.saturating_sub(combat.last_ms);
    combat.last_ms = now;
    // 召唤出来的敌怪没有生成记录：按它自己的种类登记，不然远程、震荡、瞬移的都当近战怪。
    for kind in MOB_KINDS {
        for (id, pose) in wildlife.active_of(kind) {
            combat.host.adopt(now, id, kind, &pose);
        }
    }
    let ground = ServerGround {
        terrain,
        flags: &combat.flags,
        hulls: &combat.hulls,
        penalty,
    };
    if players.is_empty() {
        combat.host.sync_gone(now, &wildlife.live_ids());
        let mobs: Vec<_> = wildlife
            .active_of_any(&MOB_KINDS)
            .into_iter()
            .filter(|(_, pose)| pose_in_sim(sim, pose))
            .collect();
        for (id, pose) in combat.host.step_knockback(now, &mobs, &ground) {
            wildlife.stride(id, pose);
        }
        super::hound::sync_down(&combat.host, wildlife, now);
        return suffocate::settle(&mut combat.host, wildlife, &ground, now, dt, sim);
    }
    // 刷怪对象按序号在在线玩家里轮流，只有一名玩家时与单机一致。
    // 名额只统计本轮目标玩家 64 格内的活跃敌怪；已满的玩家跳过，避免堵住远处玩家。
    let active_mobs = wildlife.active_of_any(&MOB_KINDS);
    let feet_mm = |f: [f64; 3]| f.map(|v| (v * 1_000.0).round() as i64);
    let n = players.len();
    let start = combat.host.view().spawn_counter as usize % n;
    for offset in 0..n {
        let turn = (start + offset) % n;
        let near = count_mobs_within_cap(&active_mobs, feet_mm(players[turn].1));
        if near >= MAX_HOSTILE_MOBS {
            continue;
        }
        let feet = players[turn].1;
        if let Some(plan) = combat.host.plan_spawn(now, near, feet, &ground) {
            let [x, y, z] = plan.feet;
            let spawn_chunk = mw_world::BlockPos::new(x, y, z).chunk();
            if sim.is_none_or(|range| range.contains(spawn_chunk)) {
                let pos_mm = [x * 1_000 + 500, y * 1_000, z * 1_000 + 500];
                // 仍消耗本轮序号和间隔，避免卡在同一只敌怪，挡住后面的中立生物。
                let serial = combat.host.view().spawn_counter;
                let denied = peaceful || !wildlife.canopy_allows(terrain, plan.feet, serial);
                let id = if denied && crate::authority::combat::is_hostile(plan.kind) {
                    None
                } else {
                    wildlife.spawn_with(plan.kind, pos_mm, plan.residency)
                };
                combat.host.finish_spawn(&plan, id, now);
            }
        }
        break;
    }
    combat.host.sync_gone(now, &wildlife.live_ids());
    // 和平难度下的所有玩家以及创造玩家都不会被锁定或追赶。
    let targets: Vec<Target> = players
        .iter()
        .filter(|(id, _)| !combat.passive.contains(id))
        .map(|&(id, f)| Target {
            key: id.0,
            pos_mm: [(f[0] * 1_000.0) as i64, (f[2] * 1_000.0) as i64],
            eye_y_mm: ((f[1] + EYE_HEIGHT) * 1_000.0) as i64,
        })
        .collect();
    let mobs: Vec<_> = wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .filter(|(_, pose)| pose_in_sim(sim, pose))
        .collect();
    let out = combat.host.step_ai(now, dt, &mobs, &targets, &ground);
    for id in out.frozen.into_iter().chain(out.idle) {
        wildlife.freeze(id);
    }
    for (id, pose) in out.strolls.into_iter().chain(out.poses) {
        wildlife.stride(id, pose);
    }
    combat.sites.note_broken(&out.broken);
    // 自爆的震荡者从生物台账拿掉；被震开的生物位姿已在 poses 里。
    for burst in out.bursts {
        wildlife.despawn(burst.mob);
    }
    let player_positions: Vec<[i64; 3]> = players.iter().map(|&(_, f)| feet_mm(f)).collect();
    let candidates: Vec<MobCandidate> = wildlife
        .active_records_of_any(&MOB_KINDS)
        .into_iter()
        .map(|r| MobCandidate {
            id: r.id,
            pose: r.pose,
            residency: r.residency,
        })
        .collect();
    let far = combat
        .host
        .step_despawn(now, &candidates, &player_positions);
    if !far.is_empty() {
        for id in far {
            wildlife.despawn(id);
        }
        combat.host.sync_gone(now, &wildlife.live_ids());
    }
    let told = super::hound::advance(
        (&mut combat.host, &mut combat.owners),
        wildlife,
        &ground,
        players,
        (now, dt),
        sim,
    );
    let spoils = suffocate::settle(&mut combat.host, wildlife, &ground, now, dt, sim);
    combat.told.extend(told);
    for hit in out.hits {
        combat.push_hit(MobHit {
            at_ms: now,
            mob: hit.mob,
            player: PlayerId(hit.player),
            damage: hit.damage,
            attacker_pos_mm: hit.attacker_pos_mm,
            knockback_mm_s: hit.knockback_mm_s,
        });
    }
    spoils
}
