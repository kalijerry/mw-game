//! 自定义玩法包的打生物、用生物与固定步长回调。
//!
//! 打生物是 `Attack` 命令，用生物是 `TendAnimal` 与 `FeedHound` 命令；包答 `Ignored`
//! 时走各自的默认接线，没有默认行为的自定义生物因此被拒。

use super::super::act_terrain::LocalTerrain;
use super::super::command::{AuthorityCommand, CommandReceipt};
use super::super::recovery::{Refusal, RefuseRule};
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::hooks::call;
use super::view::View;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::reach::{block_reach, clear_line, terrain_sight};
use mw_coord::Coord;
use mw_mod_player::PlayerRead;
use mw_packs::server::{Handled, PendingTx};
use mw_session::{Digest, OpId, PlayerId};

/// `on_actor` 的结果：已被包处理完，或继续默认路径并保留待决事务。
pub(in crate::authority) enum ActorHook {
    Done(Result<CommandReceipt>),
    Continue(Option<PendingTx>),
}

/// 触达余量，和内置的打生物、照料牲畜一致。
const REACH_SLACK: f32 = 1.0;
/// 眼高，和服务端别处核对视线用的一致。
/// 挥击节拍与允许早到的时长，和战斗包一致；装了战斗包时用它的记录。
const SWING_MS: u64 = 450;
const SWING_JITTER_MS: u64 = 150;

/// 这次操作不归任何包时返回 [`ActorHook::Continue`]，交给默认接线；成功后再提交事务。
pub(in crate::authority) fn on_actor(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> ActorHook {
    if st.packs.custom.is_empty() {
        return ActorHook::Continue(None);
    }
    let (actor, attack) = match *cmd {
        AuthorityCommand::Attack { actor_id, .. } => (actor_id, true),
        AuthorityCommand::TendAnimal { actor_id } | AuthorityCommand::FeedHound { actor_id } => {
            (actor_id, false)
        }
        _ => return ActorHook::Continue(None),
    };
    match run(st, ticket, who, (actor, attack)) {
        Ok(hook) => hook,
        Err(err) => ActorHook::Done(Err(err)),
    }
}

fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, _, now, _): (PlayerId, OpId, u64, Digest),
    (actor, attack): (u64, bool),
) -> Result<ActorHook> {
    st.ensure_player(player, ticket, now)?;
    // 不在台账里、够不着或被方块挡住的目标，包看不到，交给默认接线。
    let Some(at_mm) = aimed(st, player, actor)? else {
        return Ok(ActorHook::Continue(None));
    };
    if attack {
        swing_ready(st, player)?;
    }
    let cell = at_mm.map(|v| v.div_euclid(1_000));
    let (handled, effects, tx) = call(st, player, cell, |packs, view| {
        if attack {
            packs.attack_actor(view, player.0, actor)
        } else {
            packs.use_actor(view, player.0, actor)
        }
    })?;
    if handled == Handled::Ignored {
        return Ok(ActorHook::Continue(Some(tx)));
    }
    let piles = effects.piles(st, 0)?;
    let receipt = CommandReceipt {
        chunk: crate::coords::chunk_of_mm(at_mm),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    for pile in piles {
        st.land_spoil(pile.at, pile.item, pile.count)?;
    }
    if attack && !st.claim_swing(player) {
        let now = st.world.now_ms();
        let due = st
            .packs
            .custom_swings
            .get(&player.0)
            .map_or(0, |t| t + SWING_MS);
        st.packs.custom_swings.insert(player.0, due.max(now));
    }
    effects.finish(st)?;
    tx.commit();
    Ok(ActorHook::Done(Ok(receipt)))
}

/// 目标够得着且没有方块挡在前面时给出它的脚底位置。
fn aimed(st: &AuthorityState, player: PlayerId, actor: u64) -> Result<Option<[Coord; 3]>> {
    let Some(target) = st.wildlife.pack_actor(actor) else {
        return Ok(None);
    };
    let snap = st.players.snap(player, st.player_feet(player));
    let feet = snap.core(player.0).context("player missing")?.pose.pos;
    let at = target.pose.pos_mm;
    let pos = at.map(|v| v as f64 / 1_000.0);
    let gap = (0..3).map(|k| (pos[k] - feet[k]).powi(2)).sum::<f64>();
    if gap.sqrt() > f64::from(block_reach() + REACH_SLACK) {
        return Ok(None);
    }
    let posture = mw_player::Posture::of(snap.crouching(player.0), snap.prone(player.0));
    let height = f64::from(posture.eye_height());
    let eye = [feet[0], feet[1] + height, feet[2]];
    let cell = |p: [f64; 3]| p.map(|v| v.floor() as Coord);
    let (a, b) = (cell(eye), cell([pos[0], pos[1] + 3.0, pos[2]]));
    let (_, snapshot) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("terrain unavailable"))?;
    let lo = [0, 1, 2].map(|k| a[k].min(b[k]) - 1);
    let hi = [0, 1, 2].map(|k| a[k].max(b[k]) + 1);
    let terrain = LocalTerrain::gather(snapshot, &st.catalog.block_table, &st.chunk_revs, lo, hi);
    let boxes = terrain_sight(&terrain, &[]);
    let tall = f64::from(st.wildlife.actor_height_mm(actor)) / 1_000.0;
    let seen = [0.5, 0.9, 0.1]
        .iter()
        .any(|k| clear_line(eye, [pos[0], pos[1] + tall * k, pos[2]], &boxes));
    Ok(seen.then_some(at))
}

/// 冷却没走完时拒绝，包看不到这一下。
fn swing_ready(st: &AuthorityState, player: PlayerId) -> Result<()> {
    let need = SWING_MS - SWING_JITTER_MS;
    let left = match st.attack_cooldown_left(player) {
        Some(left) => u64::from(left),
        None => st
            .packs
            .custom_swings
            .get(&player.0)
            .map_or(0, |&last| (last + need).saturating_sub(st.world.now_ms())),
    };
    if left > 0 {
        bail!(Refusal {
            actual: need.saturating_sub(left) as i64,
            limit: need as i64,
            ..Refusal::of(RefuseRule::Cooldown)
        });
    }
    Ok(())
}

impl AuthorityState {
    /// 每个固定步长推进各自定义包。一个包出错只丢它这一步的改动。
    pub(in crate::authority) fn step_packs(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        for index in 0..self.packs.custom.len() {
            let mut view = View::new(self, None, None);
            let ran = self.packs.custom.step(index, &mut view, now);
            let effects = view.into_effects();
            let tx = match ran {
                Ok(tx) => tx,
                Err(why) => {
                    eprintln!("mw-network: server pack step failed: {why}");
                    continue;
                }
            };
            let piles = match effects.piles(self, 0) {
                Ok(piles) => piles,
                Err(why) => {
                    eprintln!("mw-network: server pack step failed: {why}");
                    continue;
                }
            };
            for pile in piles {
                self.land_spoil(pile.at, pile.item, pile.count)?;
            }
            effects.finish(self)?;
            tx.commit();
        }
        Ok(())
    }
}
