//! 底座主线实体播种、晶柱破盾实时同步与确定性 AI/回血步进。

use super::{block_name_at, ledger};
use crate::authority::combat::{base_combat as bc, MobHit};
use crate::authority::{handoff::Ledger, state::AuthorityState, writers::MAINLINE};
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    void_sanctum_crystal_positions, MainlineLedger, WardenPhase, WardenState,
    BLOCK_SANCTUM_CRYSTAL, CINDER_RIFT_DIM, ENTITY_RIFT_SENTINEL, ENTITY_SANCTUM_WARDEN,
    MS_CRYSTALS_BROKEN, RIFT_SENTINEL_ATTACK_COOLDOWN_MS, RIFT_SENTINEL_DAMAGE,
    RIFT_SENTINEL_MAX_HP, VOID_ARENA_CENTER, VOID_SANCTUM_DIM, WARDEN_P1_DAMAGE, WARDEN_P2_DAMAGE,
};
use mw_mod_player::Op;
use mw_runtime::Residency;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use mw_worldgen::{dimension::DimensionId, mainline_cinder::cinder_citadel_guard_spawns};

mod ai;
pub(in crate::authority::mainline) mod flight;

const SENTINEL_AGGRO_RANGE: f64 = 24.0;
const SENTINEL_HIT_RANGE: f64 = 2.6;
const SENTINEL_SPEED_MM_S: i64 = 3_200;
const SENTINEL_KB: (i32, i32) = (4_200, 2_400);
const WARDEN_AGGRO_RANGE: f64 = 48.0;
const WARDEN_HIT_RANGE: f64 = 6.0;
const WARDEN_KB: (i32, i32) = (6_000, 3_200);

/// 首次抵达终境圣所时：预载竞技场与 4 根晶柱区块，若首领未击败则单次生成。
pub(super) fn ensure_void_arrival(
    st: &mut AuthorityState,
    target: &DimensionId,
    next_ledger: &mut MainlineLedger,
    now_ms: u64,
) -> Result<()> {
    if !st.route.dims.is_mounted(target) {
        bail!("void_sanctum dimension not mounted");
    }
    ai::recall(st, target)?;
    let spawn = !next_ledger.warden_defeated && !next_ledger.warden_spawned;
    st.in_dim(target, |st| {
        for c in void_sanctum_crystal_positions(VOID_ARENA_CENTER)
            .into_iter()
            .chain([VOID_ARENA_CENTER, [0, 65, 18]])
        {
            let _ = st.ensure_resident(BlockPos::new(c[0], c[1], c[2]).chunk());
        }
        if spawn {
            st.wildlife.load(BlockPos::new(0, 65, 0).chunk());
            let _ = st.wildlife.spawn_with(
                ENTITY_SANCTUM_WARDEN,
                [500, 65_000, 500],
                Residency::Persistent,
            );
        }
    })?;
    if spawn {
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
    let seed = mw_worldgen::dimension::derive_seed(st.story.mainline.seed, &st.route.cur_dim);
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
            st.story.mainline.full_hp(id, RIFT_SENTINEL_MAX_HP);
            spawned = true;
        }
    }
    spawned
}

/// 按游戏时间推进当前维度的主线敌怪/首领 AI、晶柱回血与攻击冷却。
pub(super) fn step_entities(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    match st.route.cur_dim.as_str() {
        CINDER_RIFT_DIM => step_sentinels(st, now_ms),
        VOID_SANCTUM_DIM => sync_crystals(st).map(|()| step_warden(st, now_ms)),
        _ => Ok(()),
    }
}

pub(super) use ai::broadcast_dim_notice;

/// 检查已驻留的 4 根护盾晶柱方块，若被破坏则同步掩码并写入交接日志。
pub(super) fn sync_crystals(st: &mut AuthorityState) -> Result<()> {
    let Some(mut warden) = st.story.mainline.active_warden() else {
        return Ok(());
    };
    let prev_alive = warden.crystals_alive();
    let (mut changed, mut shield_broken, mut entered_phase2) = (false, false, false);
    for (idx, pos) in void_sanctum_crystal_positions(VOID_ARENA_CENTER)
        .into_iter()
        .enumerate()
    {
        if (warden.crystals_mask & (1u8 << idx)) == 0 {
            continue;
        }
        if block_name_at(st, pos).is_some_and(|n| n != BLOCK_SANCTUM_CRYSTAL) {
            let out = warden.destroy_crystal(idx);
            changed |= out.destroyed;
            shield_broken |= out.destroyed && out.shield_broken;
            entered_phase2 |= out.destroyed && out.entered_phase2;
        }
    }
    if !changed {
        return Ok(());
    }
    let mut next = st.story.mainline.ledger.clone();
    if warden.crystals_alive() == 0 {
        next.mark_milestone(MS_CRYSTALS_BROKEN)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    next.warden = Some(warden);
    let w = (
        PlayerId(MAINLINE),
        OpId(st.story.mainline.rev + 1),
        st.world.now_ms(),
        Digest(0),
    );
    ledger::commit_ledger(st, w, Ledger::Server, next, &[])?;
    if prev_alive > 0 && shield_broken {
        broadcast_dim_notice(st, "所有护盾晶柱已破碎，界核守卫护盾已解除！");
    }
    if entered_phase2 {
        broadcast_dim_notice(st, "界核守卫进入二阶段：攻击速度与伤害大幅提升！");
    }
    Ok(())
}

fn nearest_and_chase(
    st: &mut AuthorityState,
    players: &[(PlayerId, [f64; 3])],
    id: u64,
    mut pose: mw_runtime::ActorPose,
    (aggro, hit_r, spd): (f64, f64, i64),
) -> (Option<(PlayerId, [f64; 3])>, mw_runtime::ActorPose) {
    let near = nearest(players, pose.pos_mm);
    // 没有可追的人就停下：留着上一步的速度，身体会一直滑出去。
    let Some((_, feet)) = near.filter(|(_, f)| dist_sq_mm(pose.pos_mm, *f) <= sq(aggro)) else {
        ai::halt(st, id, &mut pose);
        return (near, pose);
    };
    ai::pursue(st, (id, &mut pose), feet, (spd, hit_r));
    (near, pose)
}

fn step_sentinels(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    let players = ai::hostile_targets(st);
    for (id, pose) in st.wildlife.active_of(ENTITY_RIFT_SENTINEL) {
        let rng = (
            SENTINEL_AGGRO_RANGE,
            SENTINEL_HIT_RANGE,
            SENTINEL_SPEED_MM_S,
        );
        let (Some((t, feet)), pose) = nearest_and_chase(st, &players, id, pose, rng) else {
            continue;
        };
        let next = &mut st.story.mainline.sentinel_next_ms;
        let ready = now_ms >= next.get(&id).copied().unwrap_or(0);
        if ready && dist_sq_mm(pose.pos_mm, feet) <= SENTINEL_HIT_RANGE * SENTINEL_HIT_RANGE {
            let next_ms = now_ms.saturating_add(RIFT_SENTINEL_ATTACK_COOLDOWN_MS);
            next.insert(id, next_ms);
            queue_mob_hit(
                st,
                (now_ms, id, t),
                (pose.pos_mm, feet),
                RIFT_SENTINEL_DAMAGE,
                SENTINEL_KB,
            );
        }
    }
    Ok(())
}

fn step_warden(st: &mut AuthorityState, now_ms: u64) {
    let Some(mut warden) = st.story.mainline.active_warden() else {
        return;
    };
    ai::recover(st);
    let players = ai::hostile_targets(st);
    let Some((mob_id, mut pose)) = st
        .wildlife
        .active_of(ENTITY_SANCTUM_WARDEN)
        .first()
        .copied()
    else {
        return;
    };
    ai::bring_back(st, mob_id, &mut pose);
    let near = nearest(&players, pose.pos_mm)
        .filter(|(_, f)| dist_sq_mm(pose.pos_mm, *f) <= sq(WARDEN_AGGRO_RANGE));
    let shielded = warden.shield_active();
    let (now_move, dived) = flight::step(st, (mob_id, &mut pose), shielded, near, now_ms);
    // 只有落地时才用原来的近身蓄力攻击；空中靠俯冲撞人。
    let in_range = now_move == flight::Move::Grounded
        && near.is_some_and(|(_, f)| dist_sq_mm(pose.pos_mm, f) <= sq(WARDEN_HIT_RANGE));
    let action = warden.advance(now_ms, in_range);
    st.story.mainline.ledger.warden = Some(warden);
    let swung = near.filter(|_| in_range && action.attack_damage > 0);
    let hit = swung
        .map(|t| (t, action.attack_damage))
        .or(dived.map(|t| (t, strike_damage(&warden))));
    if let Some(((t, feet), damage)) = hit {
        let who = (now_ms, mob_id, t);
        queue_mob_hit(st, who, (pose.pos_mm, feet), damage, WARDEN_KB);
    }
}

/// 俯冲撞上一下的伤害，和落地时那一击一样。
fn strike_damage(warden: &WardenState) -> u32 {
    match warden.phase {
        WardenPhase::Phase2 => WARDEN_P2_DAMAGE,
        _ => WARDEN_P1_DAMAGE,
    }
}

fn sq(v: f64) -> f64 {
    v * v
}

fn nearest(players: &[(PlayerId, [f64; 3])], from: [Coord; 3]) -> Option<(PlayerId, [f64; 3])> {
    players
        .iter()
        .copied()
        .min_by(|a, b| dist_sq_mm(from, a.1).total_cmp(&dist_sq_mm(from, b.1)))
}

fn queue_mob_hit(
    st: &mut AuthorityState,
    (now_ms, mob, player): (u64, u64, PlayerId),
    (attacker_pos_mm, feet): ([Coord; 3], [f64; 3]),
    raw_dmg: u32,
    kb: (i32, i32),
) {
    let dx = attacker_pos_mm[0] as f64 / 1_000.0 - feet[0];
    let dz = attacker_pos_mm[2] as f64 / 1_000.0 - feet[2];
    let yaw = st.player_pose(player).map_or(0.0, |p| f64::from(p.yaw));
    let reg = st.players.registry();
    let dur = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .filter(|s| bc::is_shield_item_key(&reg.get(s.item).key))
        .and_then(|s| reg.tool_durability(s))
        .map_or(0, |d| d.0);
    let (damage, rem, blocked) = bc::resolve_mob_hit_shield(yaw, dx, dz, raw_dmg, dur > 0, dur);
    if blocked {
        let amount = dur.saturating_sub(rem);
        if let (true, Ok(stage)) = (
            amount > 0,
            st.players.plan(player, Op::WearHeld { amount }, None),
        ) {
            let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
            let who = (player, OpId(0), now_ms, Digest(0));
            if !parts.is_empty()
                && st
                    .log_parts(Ledger::Server, who, Handoff::None, parts, &[])
                    .is_ok()
            {
                st.players.commit_player(player, stage, st.world.now_ms());
            }
        }
        let _ = st.online.chat.tell(player, "盾牌格挡！".into());
    }
    if damage > 0 {
        let knockback_mm_s = bc::base_knockback_mm_s(-dx, -dz, kb.0, kb.1);
        st.story.mainline.pending_hits.push(MobHit {
            at_ms: now_ms,
            mob,
            player,
            damage,
            attacker_pos_mm,
            knockback_mm_s,
        });
    }
}

fn dist_sq_mm(pos_mm: [Coord; 3], feet: [f64; 3]) -> f64 {
    (0..3)
        .map(|k| (pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum()
}
