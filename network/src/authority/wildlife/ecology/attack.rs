//! 纯底座生态生物近战攻击（含下落暴击、击退、确定性掉落与绵羊按毛色掉落）。

use super::super::base_ecology::{
    night_mob_spec, passive_animal_spec, roll_drops_deterministic, DropRule,
};
use super::farm::sheep_wool_drop;
use super::interact::check_reach;
use super::rules::is_base_ecology_kind;
use crate::authority::combat::base_combat::{apply_fall_crit, base_knockback_mm_s, is_fall_crit};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_mainline::melee_damage;
use mw_runtime::action::ResKey;
use mw_runtime::ActorPose;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, AIR};

const PLAYER_SWING_COOLDOWN_MS: u64 = 400;
const HIT_KB_MM_S: (i32, i32) = (4_000, 2_200);

/// 在 `exec_attack` 中拦截纯底座生态生物的近战攻击。
pub(in crate::authority) fn try_attack(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Option<Result<CommandReceipt>> {
    let AuthorityCommand::Attack { actor_id, .. } = *cmd else {
        return None;
    };
    let kind = st.wildlife.kind_name(actor_id)?;
    if !is_base_ecology_kind(&kind) {
        return None;
    }
    Some(attack_ecology_actor(st, ticket, who, actor_id, &kind))
}

fn attack_ecology_actor(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
    kind: &str,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let clock = st.dim.world.now_ms();
    if let Some(&until) = st.dim.wildlife.ecology().player_swing_ms.get(&player.0) {
        ensure!(clock >= until, "attack on cooldown");
    }
    let rec = st.wildlife.actor_record(actor_id).context("target gone")?;
    let feet = st.player_feet(player).context("player missing")?;
    check_reach(feet, rec.pose.pos_mm)?;
    let eco = st.dim.wildlife.ecology_mut();
    eco.adopt(actor_id, kind, clock);
    ensure!(
        eco.records.get(&actor_id).is_some_and(|r| r.hp > 0),
        "target gone"
    );
    eco.player_swing_ms
        .insert(player.0, clock.saturating_add(PLAYER_SWING_COOLDOWN_MS));
    let held = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .map(|s| st.players.registry().weapon_key(s));
    let vel_y = f64::from(st.player_rel_vel(player)[1]);
    let below = BlockPos::new(
        feet[0].floor() as Coord,
        (feet[1] - 0.05).floor() as Coord,
        feet[2].floor() as Coord,
    );
    let on_ground = st
        .dim
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .and_then(|(_, snap)| {
            snap.chunks
                .get(&below.chunk())
                .map(|c| c.get(below.local()))
        })
        .is_some_and(|id| id != AIR);
    let crit = is_fall_crit(on_ground, vel_y, false, false);
    let dmg = apply_fall_crit(melee_damage(held.as_deref()), crit);
    let remaining = st
        .dim
        .wildlife
        .ecology_mut()
        .apply_damage(actor_id, dmg)
        .context("target missing")?;
    let chunk = crate::coords::chunk_of_mm(rec.pose.pos_mm);
    let receipt = CommandReceipt {
        chunk,
        revision: u64::from(remaining),
        placements: 0,
    };
    if remaining > 0 {
        st.wildlife.mark_hurt(actor_id);
        let dx = rec.pose.pos_mm[0] as f64 / 1_000.0 - feet[0];
        let dz = rec.pose.pos_mm[2] as f64 / 1_000.0 - feet[2];
        let kb = base_knockback_mm_s(dx, dz, HIT_KB_MM_S.0, HIT_KB_MM_S.1);
        let next = ActorPose {
            vel_mm_s: [kb[0], rec.pose.vel_mm_s[1].max(kb[1]), kb[2]],
            ..rec.pose
        };
        st.wildlife.stride(actor_id, next);
        return Ok(receipt);
    }
    // 先移除目标再落战利品：即使落物失败也不会以 0 血滞留场内造成重复刷掉落。
    let sheep_wool = (kind == "base:meadow_sheep").then(|| {
        st.dim
            .wildlife
            .ecology()
            .records
            .get(&actor_id)
            .map(|r| (r.wool_color, r.sheared))
    });
    st.wildlife.kill(actor_id);
    let drops: &[DropRule] = night_mob_spec(kind)
        .map(|s| s.drops)
        .or_else(|| passive_animal_spec(kind).map(|s| s.drops))
        .unwrap_or(&[]);
    let cell = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
    let seed = st.server.world_info.0 as u64;
    for rolled in roll_drops_deterministic(seed ^ actor_id, cell, drops) {
        let mut item_name = rolled.item;
        if let Some(Some((color, sheared))) = sheep_wool {
            if item_name.strip_prefix("base:").unwrap_or(item_name) == "cloth_white" {
                match sheep_wool_drop(color, sheared) {
                    Some(wool_key) => item_name = wool_key,
                    None => continue,
                }
            }
        }
        let bare = item_name.strip_prefix("base:").unwrap_or(item_name);
        let item = table_index(st, &ResKey::plain(item_name.to_owned()))
            .or_else(|| table_index(st, &ResKey::plain(bare.to_owned())));
        if let Some(item_id) = item {
            st.land_spoil_as(writers::ECOLOGY, cell, (item_id, u32::from(rolled.count)))?;
        }
    }
    Ok(receipt)
}
