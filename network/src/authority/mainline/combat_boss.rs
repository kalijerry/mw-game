//! 底座主线实体与首领近战结算：优先于 `#[cfg(feature = "combat")]` 拦截主线敌怪与首领。

use super::combat_step::sync_crystals;
use super::{block_name_at, ledger};
use crate::authority::combat::base_combat::{apply_fall_crit, is_fall_crit};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{bail, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    melee_damage, portal_pit_cells, void_sanctum_crystal_positions, BLOCK_RETURN_PORTAL,
    ENTITY_RIFT_SENTINEL, ENTITY_SANCTUM_WARDEN, ITEM_CINDER_SHARD, ITEM_RIFT_DUST,
    ITEM_SANCTUM_TROPHY, MS_RIFT_SENTINEL_DEFEATED, RIFT_SENTINEL_MAX_HP, VOID_ARENA_CENTER,
    VOID_SANCTUM_DIM,
};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_runtime::{ActorPose, ActorSpec, RawCmd, Residency};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// 炽隙守卫实体碰撞规格。
pub(in crate::authority) const RIFT_SENTINEL_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 400,
    height_mm: 1900,
    speed_mm_s: 3200,
    residency: Residency::Persistent,
};
/// 界核守卫首领实体碰撞规格。
pub(in crate::authority) const SANCTUM_WARDEN_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 900,
    height_mm: 2800,
    speed_mm_s: 2800,
    residency: Residency::Persistent,
};

const PLAYER_SWING_COOLDOWN_MS: u64 = 400;
const MELEE_REACH: f64 = 5.5;

pub(super) use super::combat_step::{ensure_void_arrival, seed_cinder_guards, step_entities};

/// 在 `exec_attack` 中优先于 `#[cfg(feature = "combat")]` 拦截主线敌怪与首领攻击。
pub(in crate::authority) fn try_attack(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Option<Result<CommandReceipt>> {
    let AuthorityCommand::Attack { actor_id, .. } = *cmd else {
        return None;
    };
    let is_sentinel = st.wildlife.is_kind(actor_id, ENTITY_RIFT_SENTINEL);
    let is_warden = st.wildlife.is_kind(actor_id, ENTITY_SANCTUM_WARDEN);
    if !is_sentinel && !is_warden {
        return None;
    }
    Some(if is_sentinel {
        attack_sentinel(st, ticket, who, actor_id)
    } else {
        attack_warden(st, ticket, who, actor_id)
    })
}

/// 玩家破坏 `base:sanctum_crystal` 后立即同步护盾晶柱存活数并落日志。
pub(in crate::authority) fn on_block_broken(
    st: &mut AuthorityState,
    cmd: &AuthorityCommand,
) -> Result<()> {
    if st.route.cur_dim.as_str() != VOID_SANCTUM_DIM {
        return Ok(());
    }
    let AuthorityCommand::Break { pos, .. } = *cmd else {
        return Ok(());
    };
    if void_sanctum_crystal_positions(VOID_ARENA_CENTER).contains(&pos) {
        sync_crystals(st)?;
    }
    Ok(())
}

fn give(item: &str, count: u32) -> Op {
    Op::Give {
        key: ResKey::plain(item.to_owned()),
        count,
    }
}

fn attack_sentinel(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let (pose, raw) = prepare_hit(st, ticket, player, now, actor_id)?;
    let hp = st
        .story
        .mainline
        .sentinel_hp
        .entry(actor_id)
        .or_insert(RIFT_SENTINEL_MAX_HP);
    let remaining = hp.saturating_sub(raw);
    let chunk = crate::coords::chunk_of_mm(pose.pos_mm);
    let receipt = CommandReceipt {
        chunk,
        revision: u64::from(remaining),
        placements: 0,
    };
    if remaining > 0 {
        *hp = remaining;
        st.wildlife.mark_hurt(actor_id);
        return Ok(receipt);
    }
    let mut next_ledger = st.story.mainline.ledger.clone();
    next_ledger
        .mark_milestone(MS_RIFT_SENTINEL_DEFEATED)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut drops = vec![give(ITEM_CINDER_SHARD, 2), give(ITEM_RIFT_DUST, 2)];
    if next_ledger.warden_defeated {
        drops.push(give("echo_shard", 1));
    }
    let stage = st.players.plan_all(player, drops)?;
    let mut parts = vec![st.story.mainline.part(&next_ledger)?];
    parts.extend(st.player_part(player, &stage));
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    st.players.commit_player(player, stage, st.world.now_ms());
    ledger::apply(&mut st.story.mainline, next_ledger);
    st.story.mainline.sentinel_hp.remove(&actor_id);
    st.story.mainline.sentinel_next_ms.remove(&actor_id);
    st.wildlife.kill(actor_id);
    Ok(receipt)
}

fn attack_warden(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let (pose, raw) = prepare_hit(st, ticket, player, now, actor_id)?;
    sync_crystals(st)?;
    let mut next_ledger = st.story.mainline.ledger.clone();
    let Some(mut warden) = next_ledger.warden else {
        bail!("sanctum warden state missing");
    };
    let hit = warden.apply_hit(raw);
    next_ledger.warden = Some(warden);
    let chunk = crate::coords::chunk_of_mm(pose.pos_mm);
    let (mut terrain_payload, mut touched, mut trophy_stage) = (None, BTreeSet::new(), None);
    let mut added = 0u64;
    if hit.defeated {
        let out = next_ledger.record_warden_defeat();
        if out.grant_trophy {
            trophy_stage = Some(st.players.plan_all(
                player,
                vec![give(ITEM_SANCTUM_TROPHY, 1), give("echo_shard", 2)],
            )?);
        }
        if out.open_return_portal {
            let mut lines = Vec::with_capacity(9);
            for cell in portal_pit_cells(VOID_ARENA_CENTER) {
                touched.insert(BlockPos::new(cell[0], cell[1], cell[2]).chunk());
                lines.push(format!(
                    "place {} {} {} {BLOCK_RETURN_PORTAL}",
                    cell[0], cell[1], cell[2]
                ));
                added += 1;
            }
            terrain_payload = Some(lines.join("\n").into_bytes());
        }
    }
    let placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk,
        revision: u64::from(hit.remaining_hp),
        placements: placements + added,
    };
    let mut parts = vec![st.story.mainline.part(&next_ledger)?];
    if let Some(stage) = trophy_stage.as_ref() {
        parts.extend(st.player_part(player, stage));
    }
    if let Some(payload) = terrain_payload.as_ref() {
        parts.push(st.world_part(TERRAIN_ID, (player.0, op.0), payload));
    }
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    if let Some(payload) = terrain_payload {
        let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        if let Err(e) = st.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            st.void_logged(logged, player, op, now);
            bail!("return portal submit failed: {e:?}");
        }
    }
    if let Some(stage) = trophy_stage {
        st.players.commit_player(player, stage, st.world.now_ms());
    }
    ledger::apply(&mut st.story.mainline, next_ledger);
    for cc in touched {
        st.mark_chunk_dirty(cc);
    }
    if hit.entered_phase2 {
        super::combat_step::broadcast_dim_notice(
            st,
            "界核守卫进入二阶段：攻击速度与伤害大幅提升！",
        );
    }
    if hit.defeated {
        st.wildlife.kill(actor_id);
        let _ = st
            .online
            .chat
            .tell(player, "归途星门已开启！再战炽隙守卫可取得界鸣片。".into());
    } else {
        st.wildlife.mark_hurt(actor_id);
    }
    Ok(receipt)
}

fn prepare_hit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    now: u64,
    actor_id: u64,
) -> Result<(ActorPose, u32)> {
    st.ensure_player(player, ticket, now)?;
    let clock = st.story.mainline.clock();
    if let Some(&until) = st.story.mainline.player_swing_ms.get(&player.0) {
        if clock < until {
            bail!("attack on cooldown");
        }
    }
    let rec = st.wildlife.actor_record(actor_id).context("target gone")?;
    let feet = st.player_feet(player).context("player missing")?;
    let dist_sq: f64 = (0..3)
        .map(|k| (rec.pose.pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum();
    if dist_sq > MELEE_REACH * MELEE_REACH {
        bail!("out of reach");
    }
    st.story
        .mainline
        .player_swing_ms
        .insert(player.0, clock.saturating_add(PLAYER_SWING_COOLDOWN_MS));
    let held = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .map(|s| st.players.registry().weapon_key(s));
    let crit = player_is_falling_crit(st, player, feet);
    if crit {
        let _ = st.online.chat.tell(player, "下落暴击！".into());
    }
    Ok((
        rec.pose,
        apply_fall_crit(melee_damage(held.as_deref()), crit),
    ))
}

fn player_is_falling_crit(st: &AuthorityState, player: PlayerId, feet: [f64; 3]) -> bool {
    let vel_y = f64::from(st.player_rel_vel(player)[1]);
    let (x, z) = (feet[0].floor() as Coord, feet[2].floor() as Coord);
    let feet_blk = block_name_at(st, [x, feet[1].floor() as Coord, z]);
    let below_blk = block_name_at(st, [x, (feet[1] - 0.05).floor() as Coord, z]);
    let in_water = matches!(feet_blk.as_deref(), Some(n) if n.contains("water"));
    let climbing = feet_blk
        .as_deref()
        .is_some_and(mw_world::walk::is_climbable);
    let on_ground =
        !matches!(below_blk.as_deref(), Some(n) if n == "base:air" || n.contains("water"));
    is_fall_crit(on_ground, vel_y, in_water, climbing)
}
