//! 纯底座夜间敌怪确定性 AI 推进（近战追击、远程射线投射、爆裂引信蓄力与引爆）与水平移动。

use super::super::base_ecology::{night_mob_spec, NightMobAttack};
use super::rules::{dist_sq_mm, is_base_night_mob};
use super::spawn::{has_line_of_sight, CellFlags};
use super::PendingShot;
use crate::authority::combat::{base_combat as bc, MobHit};
use crate::authority::terrain::TerrainSnapshot;
use mw_coord::Coord;
use mw_runtime::ActorPose;
use mw_session::PlayerId;
use mw_world::sim_range::SimRange;

const AGGRO_RANGE_MM: i128 = 24_000;
const MELEE_COOLDOWN_MS: u64 = 1_000;
const RANGED_COOLDOWN_MS: u64 = 2_000;
const NIGHT_MOB_KB: (i32, i32) = (3_800, 2_200);
const BURST_KB: (i32, i32) = (6_400, 3_200);

pub(super) fn pose_in_sim(sim: Option<&SimRange>, pose: &ActorPose) -> bool {
    sim.is_none_or(|range| {
        let c = pose.chunk();
        range.contains_arr([c.x, c.y, c.z])
    })
}

pub(super) fn horizontal_chase(
    pose: &mut ActorPose,
    target_mm: [Coord; 3],
    speed_mm_s: u32,
    dt_ms: u64,
) {
    let dx = (i128::from(target_mm[0]) - i128::from(pose.pos_mm[0])) as f64;
    let dz = (i128::from(target_mm[2]) - i128::from(pose.pos_mm[2])) as f64;
    let dist = dx.hypot(dz);
    if dist < 1.0 {
        pose.vel_mm_s[0] = 0;
        pose.vel_mm_s[2] = 0;
        return;
    }
    let step_mm = (f64::from(speed_mm_s) * dt_ms as f64 / 1_000.0).min(dist);
    let nx = dx / dist;
    let nz = dz / dist;
    pose.pos_mm[0] = pose.pos_mm[0].saturating_add((nx * step_mm).round() as Coord);
    pose.pos_mm[2] = pose.pos_mm[2].saturating_add((nz * step_mm).round() as Coord);
    pose.vel_mm_s[0] = (nx * f64::from(speed_mm_s)).round() as i32;
    pose.vel_mm_s[2] = (nz * f64::from(speed_mm_s)).round() as i32;
    pose.yaw_mdeg = (nx.atan2(-nz).to_degrees() * 1_000.0).round() as i32;
}

use crate::authority::wildlife::Wildlife;

pub(super) fn step_ai(
    wildlife: &mut Wildlife,
    terrain: &TerrainSnapshot,
    flags: &[CellFlags],
    targets: &[(PlayerId, [Coord; 3])],
    sim: Option<&SimRange>,
    now_ms: u64,
    dt_ms: u64,
) {
    if targets.is_empty() {
        return;
    }
    let actors = wildlife.active_actors_all();
    let mut poses = Vec::new();
    let mut bursts = Vec::new();
    let mut shots = Vec::new();
    let mut hits = Vec::new();
    let aggro_sq = AGGRO_RANGE_MM * AGGRO_RANGE_MM;
    for (id, kind, _) in actors {
        if !is_base_night_mob(&kind) {
            continue;
        }
        let Some(spec) = night_mob_spec(&kind) else {
            continue;
        };
        let Some(rec) = wildlife.actor_record(id) else {
            continue;
        };
        if !pose_in_sim(sim, &rec.pose) {
            continue;
        }
        let mut pose = rec.pose;
        let Some((target_id, target_mm)) = targets
            .iter()
            .copied()
            .min_by_key(|(_, p)| dist_sq_mm(pose.pos_mm, *p))
            .filter(|(_, p)| dist_sq_mm(pose.pos_mm, *p) <= aggro_sq)
        else {
            wildlife
                .ecology_mut()
                .records
                .entry(id)
                .and_modify(|r| r.fuse_started_ms = None);
            continue;
        };
        let d2 = dist_sq_mm(pose.pos_mm, target_mm);
        let range_sq = i128::from(spec.attack_range_mm) * i128::from(spec.attack_range_mm);
        let dx = (target_mm[0] - pose.pos_mm[0]) as f64 / 1_000.0;
        let dz = (target_mm[2] - pose.pos_mm[2]) as f64 / 1_000.0;
        match spec.attack {
            NightMobAttack::Melee => {
                if d2 > range_sq {
                    horizontal_chase(&mut pose, target_mm, spec.speed_mm_s, dt_ms);
                    poses.push((id, pose));
                } else if wildlife
                    .ecology()
                    .records
                    .get(&id)
                    .is_some_and(|r| now_ms >= r.attack_ready_ms)
                {
                    if let Some(r) = wildlife.ecology_mut().records.get_mut(&id) {
                        r.attack_ready_ms = now_ms.saturating_add(MELEE_COOLDOWN_MS);
                    }
                    hits.push(MobHit {
                        at_ms: now_ms,
                        mob: id,
                        player: target_id,
                        damage: spec.damage,
                        attacker_pos_mm: pose.pos_mm,
                        knockback_mm_s: bc::base_knockback_mm_s(
                            dx,
                            dz,
                            NIGHT_MOB_KB.0,
                            NIGHT_MOB_KB.1,
                        ),
                    });
                }
            }
            NightMobAttack::Ranged {
                projectile_speed_mm_s,
            } => {
                let clear = has_line_of_sight(terrain, flags, pose.pos_mm, target_mm);
                if d2 > range_sq || !clear {
                    horizontal_chase(&mut pose, target_mm, spec.speed_mm_s, dt_ms);
                    poses.push((id, pose));
                } else if wildlife
                    .ecology()
                    .records
                    .get(&id)
                    .is_some_and(|r| now_ms >= r.attack_ready_ms)
                {
                    if let Some(r) = wildlife.ecology_mut().records.get_mut(&id) {
                        r.attack_ready_ms = now_ms.saturating_add(RANGED_COOLDOWN_MS);
                    }
                    let dist_mm = (d2 as f64).sqrt().round() as u64;
                    let travel_ms = dist_mm
                        .saturating_mul(1_000)
                        .div_ceil(u64::from(projectile_speed_mm_s.max(1)));
                    shots.push(PendingShot {
                        mob: id,
                        target: target_id.0,
                        deliver_at_ms: now_ms.saturating_add(travel_ms),
                        damage: spec.damage,
                        origin_mm: pose.pos_mm,
                        knockback_mm_s: bc::base_knockback_mm_s(
                            dx,
                            dz,
                            NIGHT_MOB_KB.0,
                            NIGHT_MOB_KB.1,
                        ),
                    });
                }
            }
            NightMobAttack::Burst {
                blast_radius_mm,
                fuse_ms,
            } => {
                let blast_sq = i128::from(blast_radius_mm) * i128::from(blast_radius_mm);
                let started = wildlife
                    .ecology()
                    .records
                    .get(&id)
                    .and_then(|r| r.fuse_started_ms);
                match started {
                    None if d2 <= range_sq => {
                        if let Some(r) = wildlife.ecology_mut().records.get_mut(&id) {
                            r.fuse_started_ms = Some(now_ms);
                        }
                    }
                    Some(_) if d2 > blast_sq => {
                        if let Some(r) = wildlife.ecology_mut().records.get_mut(&id) {
                            r.fuse_started_ms = None;
                        }
                        horizontal_chase(&mut pose, target_mm, spec.speed_mm_s, dt_ms);
                        poses.push((id, pose));
                    }
                    Some(t0) if now_ms.saturating_sub(t0) >= fuse_ms => {
                        for &(pid, pmm) in targets {
                            let pd2 = dist_sq_mm(pose.pos_mm, pmm);
                            if pd2 <= blast_sq {
                                let pd = (pd2 as f64).sqrt();
                                let ratio = (1.0 - pd / f64::from(blast_radius_mm.max(1))).max(0.2);
                                let dmg = (f64::from(spec.damage) * ratio).ceil() as u32;
                                let pdx = (pmm[0] - pose.pos_mm[0]) as f64 / 1_000.0;
                                let pdz = (pmm[2] - pose.pos_mm[2]) as f64 / 1_000.0;
                                hits.push(MobHit {
                                    at_ms: now_ms,
                                    mob: id,
                                    player: pid,
                                    damage: dmg.max(1),
                                    attacker_pos_mm: pose.pos_mm,
                                    knockback_mm_s: bc::base_knockback_mm_s(
                                        pdx, pdz, BURST_KB.0, BURST_KB.1,
                                    ),
                                });
                            }
                        }
                        bursts.push(id);
                    }
                    None => {
                        horizontal_chase(&mut pose, target_mm, spec.speed_mm_s, dt_ms);
                        poses.push((id, pose));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    for (id, pose) in poses {
        wildlife.stride(id, pose);
    }
    for id in bursts {
        wildlife.despawn(id);
    }
    let eco = wildlife.ecology_mut();
    eco.pending_shots.extend(shots);
    for hit in hits {
        eco.push_hit(hit);
    }
}
