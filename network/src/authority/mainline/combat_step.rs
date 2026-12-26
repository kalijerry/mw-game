//! 底座主线实体播种、晶柱破盾实时同步与确定性 AI/回血步进。

use super::{block_name_at, is_creative, ledger};
use crate::authority::combat::MobHit;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_mainline::{
    void_sanctum_crystal_positions, MainlineLedger, WardenState, BLOCK_SANCTUM_CRYSTAL,
    CINDER_RIFT_DIM, ENTITY_RIFT_SENTINEL, ENTITY_SANCTUM_WARDEN, MS_CRYSTALS_BROKEN,
    RIFT_SENTINEL_ATTACK_COOLDOWN_MS, RIFT_SENTINEL_DAMAGE, RIFT_SENTINEL_MAX_HP,
    VOID_ARENA_CENTER, VOID_SANCTUM_DIM,
};
use mw_runtime::Residency;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;
use mw_worldgen::mainline_cinder::cinder_citadel_guard_spawns;

mod ai;

const SENTINEL_AGGRO_RANGE: f64 = 24.0;
const SENTINEL_HIT_RANGE: f64 = 2.6;
const SENTINEL_SPEED_MM_S: i64 = 3_200;
const SENTINEL_KNOCKBACK_MM_S: i32 = 4_200;
const SENTINEL_KNOCKBACK_Y_MM_S: i32 = 2_400;
const WARDEN_AGGRO_RANGE: f64 = 48.0;
const WARDEN_HIT_RANGE: f64 = 6.0;
const WARDEN_KNOCKBACK_MM_S: i32 = 6_000;
const WARDEN_KNOCKBACK_Y_MM_S: i32 = 3_200;

/// 首次抵达终境圣所时：预载竞技场与 4 根晶柱区块，若首领未击败则单次生成。
pub(super) fn ensure_void_arrival(
    st: &mut AuthorityState,
    target: &DimensionId,
    next_ledger: &mut MainlineLedger,
    now_ms: u64,
) -> Result<()> {
    if !st.dims.is_mounted(target) {
        bail!("void_sanctum dimension not mounted");
    }
    let should_spawn = !next_ledger.warden_defeated && !next_ledger.warden_spawned;
    st.in_dim(target, |st| {
        for cell in void_sanctum_crystal_positions(VOID_ARENA_CENTER)
            .into_iter()
            .chain([VOID_ARENA_CENTER, [0, 65, 18]])
        {
            let _ = st.ensure_resident(BlockPos::new(cell[0], cell[1], cell[2]).chunk());
        }
        if should_spawn {
            let spawn_chunk = BlockPos::new(0, 65, 0).chunk();
            st.wildlife.load(spawn_chunk);
            let pos_mm = [500, 65_000, 500];
            let _ = st
                .wildlife
                .spawn_with(ENTITY_SANCTUM_WARDEN, pos_mm, Residency::Persistent);
        }
    })?;
    if should_spawn {
        next_ledger.warden_spawned = true;
        next_ledger.warden = Some(WardenState::spawn(now_ms));
    }
    Ok(())
}

/// 在炽隙裂隙堡垒 4 个守卫点播种 `base:rift_sentinel`（已存在则不重复刷）。
pub(super) fn seed_cinder_guards(st: &mut AuthorityState) -> bool {
    if !st.wildlife.active_of(ENTITY_RIFT_SENTINEL).is_empty() {
        return true;
    }
    let seed = mw_worldgen::dimension::derive_seed(st.mainline.seed, &st.cur_dim);
    let mut spawned = false;
    for [x, y, z] in cinder_citadel_guard_spawns(seed) {
        let chunk = BlockPos::new(x, y, z).chunk();
        let _ = st.ensure_resident(chunk);
        st.wildlife.load(chunk);
        let pos_mm = [x * 1_000 + 500, y * 1_000, z * 1_000 + 500];
        if let Some(id) =
            st.wildlife
                .spawn_with(ENTITY_RIFT_SENTINEL, pos_mm, Residency::Persistent)
        {
            st.mainline.sentinel_hp.insert(id, RIFT_SENTINEL_MAX_HP);
            spawned = true;
        }
    }
    spawned
}

/// 按游戏时间推进当前维度的主线敌怪/首领 AI、晶柱回血与攻击冷却。
pub(super) fn step_entities(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    match st.cur_dim.as_str() {
        CINDER_RIFT_DIM => step_sentinels(st, now_ms),
        VOID_SANCTUM_DIM => {
            sync_crystals(st)?;
            step_warden(st, now_ms);
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(super) use ai::broadcast_dim_notice;

/// 检查已驻留的 4 根护盾晶柱方块，若被破坏则同步掩码并写入交接日志。
pub(super) fn sync_crystals(st: &mut AuthorityState) -> Result<()> {
    let Some(mut warden) = st.mainline.ledger.warden else {
        return Ok(());
    };
    if !warden.is_active() {
        return Ok(());
    }
    let prev_alive = warden.crystals_alive();
    let (mut changed, mut shield_broken, mut entered_phase2) = (false, false, false);
    for (idx, pos) in void_sanctum_crystal_positions(VOID_ARENA_CENTER)
        .into_iter()
        .enumerate()
    {
        if (warden.crystals_mask & (1u8 << idx)) == 0 {
            continue;
        }
        if let Some(name) = block_name_at(st, pos) {
            if name != BLOCK_SANCTUM_CRYSTAL {
                let out = warden.destroy_crystal(idx);
                if out.destroyed {
                    changed = true;
                    shield_broken |= out.shield_broken;
                    entered_phase2 |= out.entered_phase2;
                }
            }
        }
    }
    if changed {
        let mut next = st.mainline.ledger.clone();
        if warden.crystals_alive() == 0 {
            next.mark_milestone(MS_CRYSTALS_BROKEN)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        next.warden = Some(warden);
        let who = (
            PlayerId(crate::authority::writers::MAINLINE),
            OpId(st.mainline.rev + 1),
            st.world.now_ms(),
            Digest(0),
        );
        ledger::commit_ledger(st, who, Ledger::Server, next, &[])?;
        if prev_alive > 0 && shield_broken {
            broadcast_dim_notice(st, "所有护盾晶柱已破碎，界核守卫护盾已解除！");
        }
        if entered_phase2 {
            broadcast_dim_notice(st, "界核守卫进入二阶段：攻击速度与伤害大幅提升！");
        }
    }
    Ok(())
}

fn step_sentinels(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    let players: Vec<_> = st
        .online_feet()
        .into_iter()
        .filter(|(id, _)| st.dims.current(*id).dim == st.cur_dim && !is_creative(st, *id))
        .collect();
    if players.is_empty() {
        return Ok(());
    }
    for (id, pose) in st.wildlife.active_of(ENTITY_RIFT_SENTINEL) {
        let Some(&(target, feet)) = players
            .iter()
            .min_by(|a, b| dist_sq_mm(pose.pos_mm, a.1).total_cmp(&dist_sq_mm(pose.pos_mm, b.1)))
        else {
            continue;
        };
        let dist = dist_sq_mm(pose.pos_mm, feet).sqrt();
        if dist > SENTINEL_AGGRO_RANGE {
            continue;
        }
        if let Some(next_pose) = ai::chase_pose(
            pose,
            feet,
            SENTINEL_SPEED_MM_S,
            SENTINEL_HIT_RANGE,
            ai::CHASE_STEP_MS,
            |cell| ai::can_stand_at(st, cell, false),
        ) {
            st.wildlife.stride(id, next_pose);
        }
        let pose = st.wildlife.actor_record(id).map_or(pose, |rec| rec.pose);
        let dist = dist_sq_mm(pose.pos_mm, feet).sqrt();
        if dist <= SENTINEL_HIT_RANGE
            && now_ms >= st.mainline.sentinel_next_ms.get(&id).copied().unwrap_or(0)
        {
            st.mainline
                .sentinel_next_ms
                .insert(id, now_ms.saturating_add(RIFT_SENTINEL_ATTACK_COOLDOWN_MS));
            let knockback_mm_s = ai::compute_knockback_mm_s(
                pose.pos_mm,
                feet,
                SENTINEL_KNOCKBACK_MM_S,
                SENTINEL_KNOCKBACK_Y_MM_S,
            );
            st.mainline.pending_hits.push(MobHit {
                at_ms: now_ms,
                mob: id,
                player: target,
                damage: RIFT_SENTINEL_DAMAGE,
                attacker_pos_mm: pose.pos_mm,
                knockback_mm_s,
            });
        }
    }
    Ok(())
}

fn step_warden(st: &mut AuthorityState, now_ms: u64) {
    let Some(mut warden) = st.mainline.ledger.warden else {
        return;
    };
    if !warden.is_active() {
        return;
    }
    let players: Vec<_> = st
        .online_feet()
        .into_iter()
        .filter(|(id, _)| st.dims.current(*id).dim == st.cur_dim && !is_creative(st, *id))
        .collect();
    let active = st.wildlife.active_of(ENTITY_SANCTUM_WARDEN);
    let has_actor = !active.is_empty();
    let (mob_id, mut mob_pos) = active.first().copied().unwrap_or((
        0,
        mw_runtime::ActorPose {
            pos_mm: [500, 65_000, 500],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
    ));
    let nearest = players
        .iter()
        .min_by(|a, b| dist_sq_mm(mob_pos.pos_mm, a.1).total_cmp(&dist_sq_mm(mob_pos.pos_mm, b.1)));
    if has_actor {
        if let Some(&(_, feet)) = nearest {
            if dist_sq_mm(mob_pos.pos_mm, feet) <= WARDEN_AGGRO_RANGE * WARDEN_AGGRO_RANGE {
                if let Some(next_pose) = ai::chase_pose(
                    mob_pos,
                    feet,
                    warden.movement_speed_mm_s(),
                    WARDEN_HIT_RANGE,
                    ai::CHASE_STEP_MS,
                    |cell| ai::can_stand_at(st, cell, true),
                ) {
                    st.wildlife.stride(mob_id, next_pose);
                    mob_pos = next_pose;
                }
            }
        }
    }
    let in_range = nearest.is_some_and(|&(_, f)| {
        dist_sq_mm(mob_pos.pos_mm, f) <= WARDEN_HIT_RANGE * WARDEN_HIT_RANGE
    });
    let action = warden.advance(now_ms, in_range);
    st.mainline.ledger.warden = Some(warden);
    if let (Some(&(target, feet)), true, true) = (nearest, in_range, action.attack_damage > 0) {
        let knockback_mm_s = ai::compute_knockback_mm_s(
            mob_pos.pos_mm,
            feet,
            WARDEN_KNOCKBACK_MM_S,
            WARDEN_KNOCKBACK_Y_MM_S,
        );
        st.mainline.pending_hits.push(MobHit {
            at_ms: now_ms,
            mob: mob_id,
            player: target,
            damage: action.attack_damage,
            attacker_pos_mm: mob_pos.pos_mm,
            knockback_mm_s,
        });
    }
}

fn dist_sq_mm(pos_mm: [Coord; 3], feet: [f64; 3]) -> f64 {
    (0..3)
        .map(|k| (pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum()
}
