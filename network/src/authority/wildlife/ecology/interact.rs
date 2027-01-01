//! 纯底座生态生物照料交互：喂食繁殖、牛挤奶、羊剪毛、停长金花、命名牌与拴绳。

use super::super::base_ecology::passive_animal_spec;
use super::farm::{milk_cow, shear_sheep};
use super::rules::{
    accepts_base_breed_item, is_base_passive_animal, EMPTY_BUCKET_ITEM, LEASH_ITEM, NAME_TAG_ITEM,
    SHEARS_ITEM, STASIS_BLOOM_ITEM,
};
use super::{BreedResult, LeashTarget};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::Residency;
use mw_session::{Digest, OpId, PlayerId};

const INTERACT_REACH: f64 = 5.5;
const DEFAULT_NAME_TAG: &str = "伙伴";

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

pub(super) fn check_reach(feet: [f64; 3], pos_mm: [Coord; 3]) -> Result<()> {
    let dist_sq: f64 = (0..3)
        .map(|k| (pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum();
    ensure!(dist_sq <= INTERACT_REACH * INTERACT_REACH, "out of reach");
    Ok(())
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
    let cell = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
    st.dim.wildlife.ecology_mut().adopt(actor_id, kind, clock);

    if bare == EMPTY_BUCKET_ITEM && kind == "base:meadow_cow" {
        let receipt = CommandReceipt {
            chunk,
            revision: st.dim.wildlife.ecology().rev,
            placements: 0,
        };
        let msg = milk_cow(
            st,
            who,
            actor_id,
            (slot, held_key, creative),
            cell,
            &receipt,
        )?;
        let _ = st.online.chat.tell(player, msg.to_owned());
        return Ok(receipt);
    }
    if bare == SHEARS_ITEM && kind == "base:meadow_sheep" {
        let receipt = CommandReceipt {
            chunk,
            revision: st.dim.wildlife.ecology().rev,
            placements: 0,
        };
        let msg = shear_sheep(st, who, actor_id, creative, cell, &receipt)?;
        let _ = st.online.chat.tell(player, msg.to_owned());
        return Ok(receipt);
    }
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
            BreedResult::Bred { partner } => {
                if let Some(child_id) =
                    st.dim
                        .wildlife
                        .spawn_with(kind, rec.pose.pos_mm, Residency::Persistent)
                {
                    let seed = st.server.world_info.0 as u64;
                    let eco = st.dim.wildlife.ecology_mut();
                    eco.adopt(child_id, kind, clock);
                    eco.mark_baby(child_id, clock);
                    if kind == "base:meadow_sheep" {
                        let color = eco.inherit_wool_color(seed, child_id, actor_id, partner);
                        eco.set_wool_color(child_id, color);
                    }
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
