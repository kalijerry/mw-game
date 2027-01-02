//! 纯底座生态每拍推进：和平清场、幼体成长、退场球、自然刷怪、敌怪 AI 调度与拴绳牵引。
//! 全程只依赖游戏时间 `now_ms` / `dt_ms` 与 64 位 [`Coord`]，无墙钟或线程。

use super::ai::{horizontal_chase, pose_in_sim};
use super::rules::{
    dist_sq_mm, dist_sq_xz_mm, is_base_passive_animal, DESPAWN_SOFT_DIST_MM, LEASH_MAX_DIST_MM,
    SPAWN_INTERVAL_MS,
};
use super::spawn::{build_cell_flags, collect_despawns, try_spawn_one, SpawnArgs};
use super::LeashTarget;
use crate::authority::combat::MobHit;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_runtime::ActorPose;
use mw_session::PlayerId;
use mw_world::sim_range::SimRange;

const MAX_AI_STEP_MS: u64 = 250;

impl AuthorityState {
    fn ecology_flags(&mut self) -> std::sync::Arc<[super::CellFlags]> {
        if let Some(flags) = &self.catalog.ecology_flags {
            return std::sync::Arc::clone(flags);
        }
        let built: std::sync::Arc<[super::CellFlags]> =
            std::sync::Arc::from(build_cell_flags(&self.catalog.block_names));
        std::sync::Arc::clone(self.catalog.ecology_flags.insert(built))
    }

    /// 取走主维度及所有停放额外维度中纯底座敌怪产生且尚未消费的命中记录。
    pub(in crate::authority) fn take_base_ecology_hits(&mut self) -> Vec<MobHit> {
        self.wildlifes_mut()
            .flat_map(|w| w.ecology_mut().take_hits())
            .collect()
    }

    /// 按当前世界时钟推进纯底座生物生态（敌怪刷出/退场/AI、幼体成长与拴绳牵引）。
    pub(in crate::authority) fn step_base_ecology(&mut self) -> Result<()> {
        let now_ms = self.dim.world.now_ms();
        let prev_ms = self.dim.wildlife.ecology().last_ms;
        let dt_ms = now_ms.saturating_sub(prev_ms).min(MAX_AI_STEP_MS);
        self.dim.wildlife.ecology_mut().last_ms = now_ms;
        let peaceful = self.server.srv_world.peaceful();
        let players: Vec<(PlayerId, [Coord; 3])> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .map(|(id, f)| (id, f.map(|v| (v * 1_000.0).round() as Coord)))
            .collect();
        let targets: Vec<(PlayerId, [Coord; 3])> = if peaceful {
            Vec::new()
        } else {
            players
                .iter()
                .copied()
                .filter(|(id, _)| {
                    self.players
                        .state
                        .core(id.0)
                        .is_none_or(|c| !c.mode.has_flight())
                })
                .collect()
        };
        if peaceful {
            let eco = self.dim.wildlife.ecology_mut();
            eco.pending_hits.clear();
            eco.pending_shots.clear();
        }
        // 同步新出现的纯底座个体并推进未冻结幼体成熟。
        let actors = self.dim.wildlife.active_actors_all();
        let soft_sq = i128::from(DESPAWN_SOFT_DIST_MM) * i128::from(DESPAWN_SOFT_DIST_MM);
        for (id, kind, pos_mm) in &actors {
            let eco = self.dim.wildlife.ecology_mut();
            eco.adopt(*id, kind, now_ms);
            if players
                .iter()
                .any(|(_, p)| dist_sq_mm(*pos_mm, *p) <= soft_sq)
            {
                if let Some(rec) = eco.records.get_mut(id) {
                    rec.last_seen_near_ms = now_ms;
                }
            }
        }
        self.dim.wildlife.ecology_mut().advance_growth(now_ms);
        self.deliver_ecology_shots(now_ms);

        let player_positions: Vec<[Coord; 3]> = players.iter().map(|&(_, p)| p).collect();
        let seed = self.server.world_info.0 as u64;
        let gone = collect_despawns(
            &self.dim.wildlife,
            &player_positions,
            peaceful,
            now_ms,
            seed,
        );
        for id in gone {
            self.dim.wildlife.despawn(id);
        }

        let sim = self.sim_range();
        let has_snap = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .is_some();
        let flags = has_snap.then(|| self.ecology_flags());
        let snap = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(_, s)| s);

        if let (Some(terrain), Some(flags)) = (snap, flags.as_deref()) {
            let next_spawn = self.dim.wildlife.ecology().next_spawn_ms;
            if next_spawn == 0 {
                self.dim.wildlife.ecology_mut().next_spawn_ms =
                    now_ms.saturating_add(SPAWN_INTERVAL_MS);
            } else if now_ms >= next_spawn {
                self.dim.wildlife.ecology_mut().next_spawn_ms =
                    now_ms.saturating_add(SPAWN_INTERVAL_MS);
                let is_night = self.dim.wildlife.is_night();
                let sky_penalty = self.dim.wildlife.sky_light_penalty();
                let _ = try_spawn_one(
                    &mut self.dim.wildlife,
                    SpawnArgs {
                        terrain,
                        flags,
                        players_mm: &player_positions,
                        sim: sim.as_ref(),
                        sky_penalty,
                        is_night,
                        peaceful,
                        spawn_night: self.dim.combat.is_none() && !peaceful,
                        spawn_passive: self.dim.husbandry.is_none() && !is_night,
                        now_ms,
                        seed,
                    },
                );
            }
            super::ai::step_ai(
                &mut self.dim.wildlife,
                terrain,
                flags,
                &targets,
                sim.as_ref(),
                now_ms,
                dt_ms,
            );
        }
        self.step_ecology_leashes(&players, sim.as_ref(), dt_ms);
        super::farm::step_farm_animals(self, now_ms);
        Ok(())
    }

    fn deliver_ecology_shots(&mut self, now_ms: u64) {
        let mut ready = Vec::new();
        let mut keep = Vec::new();
        for shot in std::mem::take(&mut self.dim.wildlife.ecology_mut().pending_shots) {
            if now_ms >= shot.deliver_at_ms {
                ready.push(shot);
            } else {
                keep.push(shot);
            }
        }
        let eco = self.dim.wildlife.ecology_mut();
        eco.pending_shots = keep;
        for shot in ready {
            eco.push_hit(MobHit {
                at_ms: shot.deliver_at_ms,
                mob: shot.mob,
                player: PlayerId(shot.target),
                damage: shot.damage,
                attacker_pos_mm: shot.origin_mm,
                knockback_mm_s: shot.knockback_mm_s,
            });
        }
    }

    fn step_ecology_leashes(
        &mut self,
        players: &[(PlayerId, [Coord; 3])],
        sim: Option<&SimRange>,
        dt_ms: u64,
    ) {
        let max_sq = i128::from(LEASH_MAX_DIST_MM) * i128::from(LEASH_MAX_DIST_MM);
        let moves: Vec<(u64, ActorPose)> = self
            .dim
            .wildlife
            .active_actors_all()
            .into_iter()
            .filter(|(_, kind, _)| is_base_passive_animal(kind))
            .filter_map(|(id, _, _)| {
                let leash = self.dim.wildlife.ecology().records.get(&id)?.leash?;
                let anchor_mm = match leash {
                    LeashTarget::Fence(cell) => [
                        cell[0] * 1_000 + 500,
                        cell[1] * 1_000,
                        cell[2] * 1_000 + 500,
                    ],
                    LeashTarget::Holder(pid) => players.iter().find(|(p, _)| p.0 == pid)?.1,
                };
                let rec = self.dim.wildlife.actor_record(id)?;
                if !pose_in_sim(sim, &rec.pose)
                    || dist_sq_xz_mm(rec.pose.pos_mm, anchor_mm) <= max_sq
                {
                    return None;
                }
                let mut next = rec.pose;
                horizontal_chase(&mut next, anchor_mm, 3_600, dt_ms);
                Some((id, next))
            })
            .collect();
        for (id, pose) in moves {
            self.dim.wildlife.stride(id, pose);
        }
    }
}
