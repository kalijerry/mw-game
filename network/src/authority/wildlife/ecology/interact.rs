//! 纯底座生态生物交互：玩家近战攻击（含下落暴击与确定性掉落）及照料（喂食繁殖、停长金花、命名牌与拴绳）。

use super::super::base_ecology::{
    night_mob_spec, passive_animal_spec, roll_drops_deterministic, DropRule,
};
use super::rules::{
    accepts_base_breed_item, is_base_ecology_kind, is_base_passive_animal, LEASH_ITEM,
    NAME_TAG_ITEM, STASIS_BLOOM_ITEM,
};
use super::{BreedResult, LeashTarget};
use crate::authority::combat::base_combat::{apply_fall_crit, base_knockback_mm_s, is_fall_crit};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::death_scatter::table_index;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::melee_damage;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::{ActorPose, Residency};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, AIR};

const PLAYER_SWING_COOLDOWN_MS: u64 = 400;
const INTERACT_REACH: f64 = 5.5;
const HIT_KB_MM_S: (i32, i32) = (4_000, 2_200);
const DEFAULT_NAME_TAG: &str = "伙伴";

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

/// 在 `exec` 的 `TendAnimal` 分支中拦截纯底座被动动物交互。
pub(in crate::authority) fn try_tend(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Option<Result<CommandReceipt>> {
    let AuthorityCommand::TendAnimal { actor_id } = *cmd else {
        return None;
    };
    let kind = st.wildlife.kind_name(actor_id)?;
    if !is_base_passive_animal(&kind) {
        return None;
    }
    Some(tend_ecology_animal(st, ticket, who, actor_id, &kind))
}

fn check_reach(feet: [f64; 3], pos_mm: [Coord; 3]) -> Result<()> {
    let dist_sq: f64 = (0..3)
        .map(|k| (pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum();
    ensure!(dist_sq <= INTERACT_REACH * INTERACT_REACH, "out of reach");
    Ok(())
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
    st.wildlife.kill(actor_id);
    let drops: &[DropRule] = night_mob_spec(kind)
        .map(|s| s.drops)
        .or_else(|| passive_animal_spec(kind).map(|s| s.drops))
        .unwrap_or(&[]);
    let cell = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
    let seed = st.server.world_info.0 as u64;
    for rolled in roll_drops_deterministic(seed ^ actor_id, cell, drops) {
        let bare = rolled.item.strip_prefix("base:").unwrap_or(rolled.item);
        let item = table_index(st, &ResKey::plain(rolled.item.to_owned()))
            .or_else(|| table_index(st, &ResKey::plain(bare.to_owned())));
        if let Some(item_id) = item {
            st.land_spoil_as(writers::ECOLOGY, cell, (item_id, u32::from(rolled.count)))?;
        }
    }
    Ok(receipt)
}

fn consume_one_held(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    slot: u16,
    key: String,
    receipt: &CommandReceipt,
) -> Result<()> {
    let (player, _, _, _) = who;
    let snap = st.players.snap(player, st.player_feet(player));
    let view: &(dyn PlayerRead + 'static) = &snap;
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::TakeSlot {
            slot,
            key: ResKey::plain(key),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(view, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(view, &mut stage, &checked.plan).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    if !parts.is_empty() {
        st.log_parts(
            Ledger::Command,
            who,
            Handoff::None,
            parts,
            &receipt.encode(),
        )?;
        st.players.commit_player(player, stage, st.world.now_ms());
    }
    Ok(())
}

fn tend_ecology_animal(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
    kind: &str,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let clock = st.dim.world.now_ms();
    let rec = st.wildlife.actor_record(actor_id).context("target gone")?;
    let feet = st.player_feet(player).context("player missing")?;
    check_reach(feet, rec.pose.pos_mm)?;
    let core = st.players.core(player).context("player missing")?;
    let slot = u16::try_from(core.active().selected).context("slot")?;
    let held_key = core
        .active()
        .held()
        .map(|s| st.players.registry().get(s.item).key.clone())
        .context("empty hand")?;
    let bare = held_key.strip_prefix("base:").unwrap_or(&held_key);
    let creative = core.mode == Mode::Creative;
    let chunk = crate::coords::chunk_of_mm(rec.pose.pos_mm);
    st.dim.wildlife.ecology_mut().adopt(actor_id, kind, clock);

    let (consume, msg) = if bare == STASIS_BLOOM_ITEM {
        ensure!(
            st.dim.wildlife.ecology_mut().freeze_growth(actor_id, clock),
            "not a growing baby"
        );
        (true, "已使用停长金花，幼体永久暂停成长")
    } else if bare == NAME_TAG_ITEM {
        ensure!(
            st.dim
                .wildlife
                .ecology_mut()
                .set_name_tag(actor_id, DEFAULT_NAME_TAG),
            "invalid name tag"
        );
        (true, "已为生物佩戴命名牌")
    } else if bare == LEASH_ITEM {
        let already = st
            .dim
            .wildlife
            .ecology()
            .records
            .get(&actor_id)
            .and_then(|r| r.leash);
        let next = if already == Some(LeashTarget::Holder(player.0)) {
            None
        } else {
            Some(LeashTarget::Holder(player.0))
        };
        st.dim.wildlife.ecology_mut().set_leash(actor_id, next);
        let text = if next.is_some() {
            "已拴住生物"
        } else {
            "已解开拴绳"
        };
        (next.is_some(), text)
    } else if passive_animal_spec(kind).is_some_and(|s| accepts_base_breed_item(s, &held_key)) {
        let mates = st.dim.wildlife.active_actors_all();
        match st.dim.wildlife.ecology_mut().try_feed_and_breed(
            actor_id,
            rec.pose.pos_mm,
            &mates,
            clock,
        ) {
            BreedResult::Fed => (true, "已喂食，附近另一只同种成年个体喂食后将繁殖"),
            BreedResult::Bred { .. } => {
                if let Some(child_id) =
                    st.dim
                        .wildlife
                        .spawn_with(kind, rec.pose.pos_mm, Residency::Persistent)
                {
                    st.dim.wildlife.ecology_mut().adopt(child_id, kind, clock);
                    st.dim.wildlife.ecology_mut().mark_baby(child_id, clock);
                }
                (true, "配对成功，幼体已出生")
            }
            BreedResult::NotReady => bail!("animal not ready to breed"),
            BreedResult::Ignored => bail!("animal cannot be fed"),
        }
    } else {
        bail!("unsupported interact item");
    };
    let receipt = CommandReceipt {
        chunk,
        revision: st.dim.wildlife.ecology().rev,
        placements: 0,
    };
    if consume && !creative {
        consume_one_held(st, who, slot, held_key, &receipt)?;
    }
    let _ = st.online.chat.tell(player, msg.to_owned());
    Ok(receipt)
}
