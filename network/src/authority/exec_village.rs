//! 村民与流浪商人命令：请来扣邀请函，单手/批量成交先校验背包与余量再原子落账，送走只限创造。
//! 背包改动和村庄改动写进同一条日志，崩溃恢复时一起重做。

use super::command::{AuthorityCommand, CommandReceipt};
use super::command_village::parse_batch_offer;
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::wildlife::village::DOMAIN;
use crate::authority::Refusal;
use crate::dimension::DimensionId;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::ResKey;
use mw_runtime::Domain;
use mw_session::{Digest, OpId, PlayerId};
use mw_village::{
    day_window, era_of, OfferBook, Side, INVITE_ITEM, OFFERS_JSON, OPTIONAL_OFFERS_JSON,
    WANDERING_OFFERS_JSON,
};
use mw_world::environment::DEFAULT_DAY_MS;

const INVITE: u8 = 0;
const TRADE: u8 = 1;
const TRADE_BATCH: u8 = 3;
/// 触达余量：玩家与村民的位姿各有一刻的滞后。
const REACH_SLACK: f32 = 2.0;

pub(super) fn run_village(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let before = st.wildlife.village.clone();
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    if done.is_err() {
        st.wildlife.village = before;
    }
    super::exec_life::settle(st, who, now, done)
}

fn build_book(is_wandering: bool, has_item: impl Fn(&str) -> bool) -> Result<OfferBook> {
    if is_wandering {
        OfferBook::with_present_items(WANDERING_OFFERS_JSON, r#"{"offers":[]}"#, has_item)
    } else {
        OfferBook::with_present_items(OFFERS_JSON, OPTIONAL_OFFERS_JSON, has_item)
    }
    .map_err(|e| anyhow!("{e:?}"))
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Village {
        op,
        id,
        pos_mm,
        ref offer,
    } = *cmd
    else {
        bail!("not a village command");
    };
    ensure!(st.route.cur_dim == DimensionId::main(), "no villagers here");
    st.ensure_player(player, ticket, now)?;
    let feet = st.player_feet(player).context("not placed yet")?;
    let at = if op == INVITE {
        pos_mm
    } else {
        st.wildlife
            .villager_pose(id)
            .context("no such villager")?
            .pos_mm
    };
    let dist = (0..3)
        .map(|k| (at[k] as f64 / 1000.0 - feet[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    ensure!(
        dist <= f64::from(block_reach() + REACH_SLACK),
        Refusal::reach(dist, f64::from(block_reach() + REACH_SLACK))
    );
    let receipt = CommandReceipt {
        chunk: crate::coords::chunk_of_mm(at),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    let pre = st.wildlife.village.rev;
    let next_rev = pre.checked_add(1).context("village rev exhausted")?;
    let (change, spawned, signal_offer) = match op {
        INVITE => {
            let spot = at.map(|v| v as f64 / 1000.0);
            ensure!(
                super::presence::clear(st, ticket, spot, spot),
                "spot is occupied"
            );
            let (creative, holding_invite) = {
                let snap = st.players.snap(player, st.player_feet(player));
                let core = snap.core(player.0).context("player missing")?;
                let held = core.active().held().map(|s| snap.registry().get(s.item));
                (
                    core.mode == Mode::Creative,
                    held.is_some_and(|d| d.key == INVITE_ITEM),
                )
            };
            let inv_change = if !creative {
                ensure!(holding_invite, "no invitation in hand");
                Some((false, INVITE_ITEM.to_owned(), 1))
            } else {
                None
            };
            let stage = prepare_player_stage(st, player, inv_change.as_ref())?;
            let home = at.map(|v| v.div_euclid(1_000));
            let new = st.wildlife.spawn_villager(at)?;
            st.wildlife.village.state.settle(new, home);
            (stage, Some(new), "")
        }
        TRADE | TRADE_BATCH => {
            let (offer_id, lots) = if op == TRADE_BATCH {
                parse_batch_offer(offer)?
            } else {
                (offer.as_str(), 1)
            };
            let (era, book) = {
                let snap = st.players.snap(player, st.player_feet(player));
                let core = snap.core(player.0).context("player missing")?;
                let inv = core.active();
                let era = era_of(|k| snap.registry().id(k).is_some_and(|i| inv.inv.count(i) > 0));
                let is_wandering = st
                    .wildlife
                    .village
                    .state
                    .wandering
                    .active()
                    .is_some_and(|w| w.trader_id == id);
                let book = build_book(is_wandering, |k| snap.registry().id(k).is_some())?;
                (era, book)
            };
            let now_ms = st.wildlife.environment().sim_ms();
            let (day, slot) = day_window(now_ms, DEFAULT_DAY_MS);
            let mut probe = st.wildlife.village.seen_by(player.0);
            let quote = probe
                .quote_at(&book, id, offer_id, lots, era, day, slot, now_ms)
                .map_err(|e| anyhow!("{e:?}"))?;
            let inv_change = (quote.side == Side::Buy, quote.item.clone(), quote.items);
            // 先校验并预演玩家背包改动，失败时完全不碰村庄状态。
            let stage = prepare_player_stage(st, player, Some(&inv_change))?;
            probe
                .try_commit(&book, id, &quote)
                .map_err(|e| anyhow!("{e:?}"))?;
            let coins_after = probe.coins;
            probe.coins = 0;
            probe.hero = None;
            st.wildlife.village.state = probe;
            st.wildlife.village.purses.insert(player.0, coins_after);
            (stage, None, offer_id)
        }
        _ => {
            let creative = {
                let snap = st.players.snap(player, st.player_feet(player));
                let core = snap.core(player.0).context("player missing")?;
                core.mode == Mode::Creative
            };
            ensure!(creative, "only creative can dismiss");
            ensure!(
                st.wildlife.village.state.member(id).is_some(),
                "cannot dismiss non-resident"
            );
            st.wildlife.village.state.leave(id);
            (PlayerStage::default(), None, "")
        }
    };
    st.wildlife.village.rev = next_rev;
    let done = commit_log(st, who, change, pre, next_rev, &receipt);
    match (&done, spawned) {
        (Err(_), Some(new)) => st.wildlife.despawn(new),
        (Ok(()), _) if op != INVITE && op != TRADE && op != TRADE_BATCH => {
            st.wildlife.despawn(id);
        }
        _ => {}
    }
    if done.is_ok() {
        quest_signals(st, player, op, signal_offer);
    }
    done.map(|()| receipt)
}

fn quest_signals(st: &mut AuthorityState, player: PlayerId, op: u8, offer: &str) {
    use super::quest::watch::signal;
    match op {
        INVITE => signal(st, player, "village:settled", 1),
        TRADE | TRADE_BATCH => {
            super::quest::advancements::record_trade(st, player);
            signal(st, player, "village:traded", 1);
            signal(st, player, &format!("village:traded/{offer}"), 1);
        }
        _ => {}
    }
}

fn prepare_player_stage(
    st: &AuthorityState,
    player: PlayerId,
    change: Option<&(bool, String, u32)>,
) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    if let Some((give, key, count)) = change {
        let snap = st.players.snap(player, st.player_feet(player));
        let key = ResKey::plain(key.clone());
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: if *give {
                Op::Give { key, count: *count }
            } else {
                Op::Take { key, count: *count }
            },
        };
        let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

fn commit_log(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    stage: PlayerStage,
    pre: u64,
    post: u64,
    receipt: &CommandReceipt,
) -> Result<()> {
    let player = who.0;
    let mut parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    parts.push(Part {
        name: DOMAIN.to_owned(),
        pre,
        post,
        stage: st.wildlife.village.encode(),
    });
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let world_now = st.world.now_ms();
    st.players.commit_stage(stage, world_now);
    Ok(())
}

#[cfg(test)]
mod tests;
