//! 挖掘、使用方块与拾取：经 `mw_actions::base::run_base` 核对，再按域提交。
//!
//! 提交顺序：先提交世界里的唯一写者（地形或掉落，一次 `World::submit`，失败时状态未变），
//! 再提交玩家表（已核对的修订不可失败），最后封存会话回执并标脏。
//! 被拒时与背包命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次挖或拾。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
pub(super) use super::exec_act_commit::Planned;
use super::exec_act_commit::{chunk_of_cell, commit_stages};
use super::pack_wire::hooks;
use super::recovery::{Refusal, RefuseRule};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base_dig, BaseViews};
use mw_actions::{face_neighbor, Action, ContainerOp, Request};
use mw_coord::Coord;
use mw_mod_containers::CONTAINERS_ID;
use mw_mod_drops::DROPS_ID;
use mw_mod_player::PlayerRead;
use mw_runtime::action::ScopeKey;
use mw_runtime::action::{Pin, Scope};
use mw_session::{Digest, OpId, PlayerId};

/// 已通过票据与会话准入的挖掘、使用与拾取命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_act(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    super::farm::plan::begin(st);
    super::husbandry::plan::begin(st);
    let broken = super::farm::plan::peek_break(st, cmd);
    let pen_broken = super::husbandry::plan::peek_break(st, cmd);
    let xp_before = super::exec_xp::capture(st, player, cmd);
    let mut dug = None;
    let done = check_and_commit(st, ticket, (player, op, now, digest), cmd, &mut dug);
    match done {
        Ok(receipt) => {
            if matches!(cmd, AuthorityCommand::Break { .. }) && !st.creative(player) {
                st.diets.record_activity(
                    player.0,
                    mw_mod_diet::Activity {
                        blocks_broken: 1,
                        ..Default::default()
                    },
                );
            }
            super::exec_xp::settle(st, player, xp_before, dug.as_ref());
            if let Some(dug) = &dug {
                super::exec_act_commit::after_dig(st, player, dug)?;
            }
            super::farm::plan::settle(st, broken, st.world.now_ms());
            super::husbandry::plan::settle(st, pen_broken);
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn check_and_commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    dug: &mut Option<mw_actions::enchant::DigTuning>,
) -> Result<CommandReceipt> {
    if let Some(done) = super::voyage::use_block(st, ticket, who, cmd)? {
        return Ok(done);
    }
    if cmd.in_craft() {
        return super::exec_pocket::run_pocket(st, ticket, who, cmd);
    }
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let feet = mw_mod_player::PlayerRead::core(&snap, player.0)
        .map(|c| c.pose.pos)
        .ok_or_else(|| anyhow!("player missing"))?;
    let mut expect = Vec::new();
    let mut drops = DropsSnap::new(None, st.world.revision(DROPS_ID).unwrap_or(0));
    // 目标区块、请求动作与需要拷贝的方块范围。
    let (action, chunk, cells) = match *cmd {
        AuthorityCommand::Break {
            pos,
            face,
            expect_chunk_rev,
        } => {
            super::exec_act_commit::pin_chunk(&mut expect, pos, expect_chunk_rev);
            (Action::Break { pos, face }, chunk_of_cell(pos), vec![pos])
        }
        AuthorityCommand::Use {
            pos,
            face,
            hand,
            look,
            expect_chunk_rev,
        } => {
            super::exec_act_commit::pin_chunk(&mut expect, pos, expect_chunk_rev);
            let target = face_neighbor(pos, face).ok_or_else(|| anyhow!("bad face"))?;
            (
                Action::UseBlock {
                    pos,
                    face,
                    hand,
                    look,
                },
                chunk_of_cell(pos),
                vec![pos, target],
            )
        }
        AuthorityCommand::Pickup {
            drop_id,
            expect_drop_rev,
        } => {
            let (snap, at, _) =
                super::drop_space::plan_pickup(st, player, drop_id, expect_drop_rev, &mut expect)?;
            drops = snap;
            (Action::Pickup { drop_id }, chunk_of_cell(at), vec![at])
        }
        AuthorityCommand::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev,
        } => {
            if expect_rev != 0 {
                expect.push(Pin {
                    scope: Scope {
                        domain: CONTAINERS_ID,
                        key: ScopeKey::Block(pos),
                    },
                    rev: expect_rev,
                });
            }
            let op = ContainerOp { kind, slot, count };
            (Action::Container { pos, op }, chunk_of_cell(pos), vec![pos])
        }
        _ => bail!("not an action command"),
    };
    // 区块可编辑权：被点方块、放置位置与掉落所在区块都要有。
    for cell in &cells {
        st.grants
            .can_edit(ticket, chunk_of_cell(*cell))
            .ok_or_else(|| Refusal::of(RefuseRule::NoAccess))?;
        if !st.claims_allow_edit(player, *cell) {
            bail!(Refusal::of(RefuseRule::NoAccess));
        }
    }
    let (snapshot, table) = (
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .ok_or_else(|| anyhow!("terrain unavailable"))?
            .1,
        &st.block_table,
    );
    let terrain = match action {
        Action::Pickup { .. } => {
            LocalTerrain::gather(snapshot, table, &st.chunk_revs, [0; 3], [-1; 3])
        }
        _ => {
            let core = snap.core(player.0);
            let bonus = core.map_or(0, |c| c.active().loadout(snap.registry()).reach_bonus());
            super::act_window::within_coarse_reach(feet, &cells, bonus)?;
            let feet = feet.map(|v| v.floor() as Coord);
            let held = core
                .and_then(|p| p.active().held())
                .map(|h| snap.registry().get(h.item).key.as_str());
            let joined = held.and_then(|h| super::line_join::of_use(snapshot, table, &action, h));
            let what = (held, joined);
            super::act_window::around(snapshot, table, &st.chunk_revs, (&cells, feet), what)
        }
    };
    let boxes = st.chests.snap_at(&cells, st.world.now_ms());
    let rules = st.place_rules();
    let spawn_view = super::exec_throw::SpawnView::new(st);
    let action = {
        let probe = BaseViews {
            player: &snap,
            terrain: &terrain,
            containers: &boxes,
            drops: &drops,
            gate: &rules.as_ref(),
        };
        super::tool_use::resolve(&probe, player, action)
    };
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: if matches!(action, Action::Break { .. }) {
            &spawn_view
        } else {
            &drops
        },
        gate: &rules.as_ref(),
    };
    if let Some(done) = hooks::on_use(st, &views, who, cmd)? {
        return Ok(done);
    }
    // 农耕钩子：开垦、种植与收获不是基础规则认识的放置，核对通过就直接给出计划。
    if let Action::UseBlock {
        pos, face, hand: 0, ..
    } = action
    {
        let expect_rev = match *cmd {
            AuthorityCommand::Use {
                expect_chunk_rev, ..
            } => expect_chunk_rev,
            _ => 0,
        };
        if let Some(key) = super::factory::card::check(&views, player, pos, expect_rev)? {
            return st.apply_card(who, pos, key);
        }
        if let Some(done) = super::fishing::hook(st, &views, player, (pos, face), expect_rev)? {
            // 有些右键会改到点中区块之外（区域封存盘），写到的区块都要有编辑权。
            if let super::fishing::Used::Commit(p) = &done {
                super::exec_act_commit::may_write(st, ticket, &p.outcome.stages.terrain)?;
            }
            return done.finish(st, who, cmd);
        }
        let now_ms = st.world.now_ms();
        if let Some(p) = super::farm::plan::plan_use(st, &views, player, pos, expect_rev, now_ms)? {
            return super::exec_act_commit::commit(st, who, cmd, p);
        }
        if let Some(p) =
            super::husbandry::plan::plan_use(st, &views, player, pos, expect_rev, now_ms)?
        {
            return super::exec_act_commit::commit(st, who, cmd, p);
        }
    }
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action,
        expect,
    };
    let mut dig = st.dig.get(&player.0).copied().unwrap_or_default();
    let world = mw_actions::enchant::DigWorld {
        seed: st.world_seed,
        now_ms: req.now_ms,
        recipes: st.players.recipes.clone(),
    };
    let tuning = super::exec_act_commit::tune(&views, player.0, &req.action, world, &mut dig);
    let mut outcome = match run_base_dig(&views, &req, tuning.as_ref()) {
        Ok(outcome) => outcome,
        Err(r) => {
            if let (Action::UseBlock { .. }, mw_runtime::action::Reject::Invalid(why)) =
                (&req.action, &r)
            {
                if why.starts_with("需要先完成研究") {
                    st.notice_blocked(why);
                }
            }
            let target = (!matches!(req.action, Action::Pickup { .. })).then(|| cells[0]);
            return Err(Refusal::measured(r, &views, player.0, target));
        }
    };
    let asked = (&views, &terrain);
    let taken = hooks::on_break(st, asked, &req, tuning.as_ref(), &mut outcome)?;
    super::exec_act_commit::may_write(st, ticket, &outcome.stages.terrain)?;
    if matches!(req.action, Action::UseBlock { .. }) {
        let placed: Vec<_> = outcome.stages.terrain.iter().collect();
        st.gate_charges(player, &placed)?;
        st.chests
            .create_placed(&st.block_table, &placed, &mut outcome.stages.containers)?;
    }
    let (extra, effects) = taken.map_or((None, None), |(lines, fx)| (lines, Some(fx)));
    let parts = (chunk, outcome.stages, outcome.handoff);
    let receipt = commit_stages(st, who, cmd, parts, extra)?;
    if let Some(effects) = effects {
        effects.say(st, player)?;
    }
    if tuning.is_some() {
        st.dig.insert(player.0, dig);
        *dug = tuning;
    }
    Ok(receipt)
}
