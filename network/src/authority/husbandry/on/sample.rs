//! 野外采样：手持采样针攻击牲畜、野生动物或敌怪，不造成伤害，用掉一根针换一份类群档案。
//! 没拿针、或目标取不到档案时返回 `None`，照常走狩猎与战斗。

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::Refusal;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_husbandry::host::sample_archive;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::Coord;

/// 采样针物品键名。
const NEEDLE: &str = "tool_sampling_needle";
/// 触达余量：与狩猎一致。
const REACH_SLACK: f32 = 1.0;

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Option<Result<CommandReceipt>> {
    let AuthorityCommand::Attack { actor_id, .. } = *cmd else {
        return None;
    };
    if crate::authority::mainline::held_item_key(st, who.0).as_deref() != Some(NEEDLE) {
        return None;
    }
    let (_, species, pos_mm) = st
        .wildlife
        .active_actors()
        .into_iter()
        .find(|(id, _, _)| *id == actor_id)?;
    let archive = sample_archive(&species)?;
    Some(sample(st, ticket, who, pos_mm, archive))
}

fn sample(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos_mm: [Coord; 3],
    archive: &str,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_feet(player));
    let feet = snap.core(player.0).context("player missing")?.pose.pos;
    let dist = (0..3)
        .map(|k| ((pos_mm[k] as f64) / 1_000.0 - feet[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    if dist > f64::from(block_reach() + REACH_SLACK) {
        bail!(Refusal::reach(dist, f64::from(block_reach() + REACH_SLACK)));
    }
    let mut stage = PlayerStage::default();
    let ops = [
        Op::Take {
            key: ResKey::plain(NEEDLE.to_owned()),
            count: 1,
        },
        Op::Give {
            key: ResKey::plain(archive.to_owned()),
            count: 1,
        },
    ];
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    drop(snap);
    let receipt = CommandReceipt {
        chunk: crate::coords::chunk_of_mm(pos_mm),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
                crate::authority::terrain::TERRAIN_ID,
            )
            .map_or(0, |(_, t)| t.placements),
    };
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let world_now = st.world.now_ms();
    st.players.commit_stage(stage, world_now);
    Ok(receipt)
}
