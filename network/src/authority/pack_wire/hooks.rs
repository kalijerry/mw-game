//! 自定义玩法包（[`mw_packs::server`]）的操作回调。
//!
//! 回调在默认规则核对通过之后、提交之前调用；改动先记下，操作成功才生效。

use super::super::act_terrain::LocalTerrain;
use super::super::command::{AuthorityCommand, CommandReceipt};
use super::super::recovery::{Refusal, RefuseRule};
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
pub(in crate::authority) use super::view::Effects;
use super::view::{name_at, View};
use anyhow::{bail, Result};
use mw_actions::base::{run_base_dig, BaseStages, BaseViews};
use mw_actions::enchant::DigTuning;
use mw_actions::reach::{check_aim_within, terrain_sight, Sight};
use mw_actions::{Action, Outcome, Request};
use mw_coord::{coord, Coord};
use mw_packs::server::{Handled, PendingTx, ServerPacks};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, CHUNK_SIZE, LOOK_USE_ONLY};

/// `on_use` 的结果：已被包或 `LOOK_USE_ONLY` 结束，或继续默认路径并保留待决事务。
pub(in crate::authority) enum UseHook {
    Done(CommandReceipt),
    Continue(Option<PendingTx>),
}

/// `on_break` 的结果：可选接管掉落及待决事务（操作提交成功后才提交）。
pub(in crate::authority) struct BreakHook {
    pub(in crate::authority) taken: Option<Taken>,
    pub(in crate::authority) tx: Option<PendingTx>,
}

/// 问一遍各包。任一包拒绝时已自动逆序回滚，原因回给玩家，整次操作按拒绝收尾。
pub(super) fn call(
    st: &mut AuthorityState,
    player: PlayerId,
    home: [Coord; 3],
    ask: impl FnOnce(&ServerPacks, &mut View<'_>) -> Result<(Handled, PendingTx), String>,
) -> Result<(Handled, Effects, PendingTx)> {
    let mut view = View::new(st, Some(player.0), Some(home));
    let answer = ask(&st.packs.custom, &mut view);
    let effects = view.into_effects();
    match answer {
        Ok((handled, tx)) => Ok((handled, effects, tx)),
        Err(why) => {
            eprintln!(
                "mw-network: server pack rejected player {}: {why}",
                player.0
            );
            st.online.chat.tell(player, why)?;
            bail!(Refusal::of(RefuseRule::Unknown));
        }
    }
}

/// 掉落域的文本命令，没有掉落时为 `None`。`others` 是同一操作里默认规则要生成的堆数。
fn drop_lines(st: &AuthorityState, fx: &Effects, others: usize) -> Result<Option<Vec<u8>>> {
    let line = |p: super::view::Pile| {
        let center = p.at.map(|v| v as f64 + 0.5);
        let velocity = [0.0, 2.0, 0.0];
        super::super::exec_throw::spawn_line(st, None, (center, velocity), (p.item, p.count, 400))
    };
    let lines: Vec<String> = fx.piles(st, others)?.into_iter().map(line).collect();
    Ok((!lines.is_empty()).then(|| lines.join("\n").into_bytes()))
}

/// 包接管的一次挖掘：要另外生成的掉落，和提交后要发的提示。
pub(in crate::authority) type Taken = (Option<Vec<u8>>, Effects);

/// 挖掘默认规则核对通过后问各包。有包接管时，`outcome` 换成按“不掉落”重算的结果。
pub(in crate::authority) fn on_break(
    st: &mut AuthorityState,
    (views, terrain): (&BaseViews<'_>, &LocalTerrain),
    req: &Request,
    tuning: Option<&DigTuning>,
    outcome: &mut Outcome<BaseStages>,
) -> Result<BreakHook> {
    let empty = BreakHook {
        taken: None,
        tx: None,
    };
    let Action::Break { pos, .. } = req.action else {
        return Ok(empty);
    };
    if st.packs.custom.is_empty() {
        return Ok(empty);
    }
    let [x, y, z] = mw_mod_terrain::home(terrain, pos);
    let at = BlockPos::new(x, y, z);
    let snapshot = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    let block = name_at(snapshot.map(|(_, t)| t), &st.catalog.block_names, at).cloned();
    let Some(block) = block else { return Ok(empty) };
    let player = PlayerId(req.player);
    let (handled, effects, tx) = call(st, player, pos, |packs, view| {
        packs.break_block(view, player.0, at, &block)
    })?;
    if handled == Handled::Ignored {
        return Ok(BreakHook {
            taken: None,
            tx: Some(tx),
        });
    }
    let face = mw_actions::base::brk::BREAK_NO_DROP;
    let req = Request {
        action: Action::Break { pos, face },
        ..req.clone()
    };
    *outcome = run_base_dig(views, &req, tuning)
        .map_err(|r| Refusal::measured(r, views, player.0, Some(pos)))?;
    let others = outcome.stages.drops.spawns().len();
    let lines = drop_lines(st, &effects, others)?;
    Ok(BreakHook {
        taken: Some((lines, effects)),
        tx: Some(tx),
    })
}

/// 主手右键方块：问各包，返回 [`UseHook::Done`] 表示这次操作到此为止。只交给包的右键
/// （[`LOOK_USE_ONLY`]）没人接时也到此为止，不走默认规则。
pub(in crate::authority) fn on_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<UseHook> {
    let AuthorityCommand::Use {
        pos,
        look: LOOK_USE_ONLY,
        ..
    } = *cmd
    else {
        return ask_use(st, views, who, cmd);
    };
    // 有机器窗口或自带右键用途的工厂方块，与单机一样不问包。
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let machine = st
        .factory
        .as_ref()
        .is_some_and(|f| f.window_for(pos, |_| true).is_some() || f.state().industry.usable(at));
    if !machine {
        match ask_use(st, views, who, cmd)? {
            UseHook::Done(done) => return Ok(UseHook::Done(done)),
            UseHook::Continue(tx) => {
                if let Some(tx) = tx {
                    tx.commit();
                }
            }
        }
    }
    Ok(UseHook::Done(unchanged(st, at)))
}

/// 不改任何东西的回执。
fn unchanged(st: &AuthorityState, at: BlockPos) -> CommandReceipt {
    CommandReceipt {
        chunk: at.chunk(),
        revision: st.world.revision(TERRAIN_ID).unwrap_or(0),
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    }
}

/// 核对触达和视线后问各包。返回 [`UseHook::Done`] 表示包接管了这次操作。
fn ask_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<UseHook> {
    let AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        expect_chunk_rev,
        ..
    } = *cmd
    else {
        return Ok(UseHook::Continue(None));
    };
    if st.packs.custom.is_empty() {
        return Ok(UseHook::Continue(None));
    }
    let player = who.0;
    // 目标核对不过的交给默认规则去拒，包看不到这次操作。
    let aimed = [pos];
    let boxes = terrain_sight(views.terrain, &aimed);
    let chunk = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let Some(eye) = views.eye(player.0) else {
        return Ok(UseHook::Continue(None));
    };
    let reach = views.reach(player.0);
    let seen = check_aim_within(reach, eye, pos, Sight::Block, &boxes).is_ok();
    let fresh = expect_chunk_rev == 0 || views.terrain.chunk_rev(chunk) == Some(expect_chunk_rev);
    if !seen || !fresh || views.terrain.block(pos).is_none() {
        return Ok(UseHook::Continue(None));
    }
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let (handled, effects, tx) = call(st, player, pos, |packs, view| {
        packs.use_block(view, player.0, at, face)
    })?;
    if handled == Handled::Ignored {
        return Ok(UseHook::Continue(Some(tx)));
    }
    let receipt = match drop_lines(st, &effects, 0)? {
        Some(extra) => super::super::exec_act_commit::commit_stages(
            st,
            who,
            cmd,
            (at.chunk(), BaseStages::default(), None),
            Some(extra),
        )?,
        None => unchanged(st, at),
    };
    effects.finish(st)?;
    tx.commit();
    Ok(UseHook::Done(receipt))
}
