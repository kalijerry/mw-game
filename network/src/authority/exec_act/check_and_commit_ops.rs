//! 从 `exec_act` 拆出：`check_and_commit`。

use super::*;

mod chain;
pub(super) fn check_and_commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    (cmd, chain, sneak): (&AuthorityCommand, bool, Option<bool>),
    dug: &mut Option<mw_actions::enchant::DigTuning>,
) -> Result<CommandReceipt> {
    if let Some(done) = super::super::voyage::use_block(st, ticket, who, cmd)? {
        return Ok(done);
    }
    if let Some(done) = super::super::mainline::use_block(st, ticket, who, cmd)? {
        return Ok(done);
    }
    if cmd.in_craft() {
        return super::super::exec_pocket::run_pocket(st, ticket, who, cmd);
    }
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let (pose, players) = (st.player_pose(player), &st.players);
    let snap = players.snap_pose(player, pose).sneaking(sneak);
    let feet = mw_mod_player::PlayerRead::core(&snap, player.0)
        .map(|c| c.pose.pos)
        .ok_or_else(|| anyhow!("player missing"))?;
    let mut expect = Vec::new();
    let mut drops = DropsSnap::new(None, st.world.revision(DROPS_ID).unwrap_or(0));
    let picked = match *cmd {
        AuthorityCommand::Break { pos, .. } if chain => chain::pick(st, ticket, player, pos),
        _ => None,
    };
    let (action, chunk, cells) = match *cmd {
        AuthorityCommand::Break {
            pos,
            face,
            expect_chunk_rev,
        } => {
            super::super::exec_act_commit::pin_chunk(&mut expect, pos, expect_chunk_rev);
            (Action::Break { pos, face }, chunk_of_cell(pos), vec![pos])
        }
        AuthorityCommand::Use {
            pos,
            face,
            hand,
            look,
            expect_chunk_rev,
        } => {
            super::super::exec_act_commit::pin_chunk(&mut expect, pos, expect_chunk_rev);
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
            let (snap, at, _) = super::super::drop_space::plan_pickup(
                st,
                player,
                drop_id,
                expect_drop_rev,
                &mut expect,
            )?;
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
    let (_, snapshot) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("terrain unavailable"))?;
    let table = &st.catalog.block_table;
    let terrain = match action {
        Action::Pickup { .. } => {
            LocalTerrain::gather(snapshot, table, &st.chunk_revs, [0; 3], [-1; 3])
        }
        _ => {
            let core = snap.core(player.0);
            let bonus = core.map_or(0, |c| c.active().loadout(snap.registry()).reach_bonus());
            super::super::act_window::within_coarse_reach(feet, &cells, bonus)?;
            let feet = feet.map(|v| v.floor() as Coord);
            let held = core
                .and_then(|p| p.active().held())
                .map(|h| snap.registry().get(h.item).key.as_str());
            let joined =
                held.and_then(|h| super::super::line_join::of_use(snapshot, table, &action, h));
            let what = (held, joined);
            // 连锁带出的格子不过触达，只要拷进视图。
            let more = picked.iter().flat_map(|p| p.cells.iter().copied());
            let all: Vec<_> = cells.iter().copied().chain(more).collect();
            super::super::act_window::around(snapshot, table, &st.chunk_revs, (&all, feet), what)
        }
    };
    let boxes = st.chests.snap_at(&cells, st.world.now_ms());
    let rules = st.place_rules();
    let spawn_view = super::super::exec_throw::SpawnView::new(st);
    let action = {
        let probe = BaseViews {
            player: &snap,
            terrain: &terrain,
            containers: &boxes,
            drops: &drops,
            gate: &rules.as_ref(),
        };
        let crouch = snap.crouching(player.0);
        super::super::tool_use::resolve(&probe, player, crouch, table, action)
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
    let use_tx = match hooks::on_use(st, &views, who, cmd)? {
        hooks::UseHook::Done(done) => return Ok(done),
        hooks::UseHook::Continue(tx) => tx,
    };
    // 农耕钩子：开垦、种植与收获不是基础规则认识的放置，核对通过就直接给出计划。
    if let Action::UseBlock {
        pos,
        face,
        hand: 0,
        look,
    } = action
    {
        let expect_rev = match *cmd {
            AuthorityCommand::Use {
                expect_chunk_rev, ..
            } => expect_chunk_rev,
            _ => 0,
        };
        if let Some(key) = super::super::factory::card::check(&views, player, pos, expect_rev)? {
            let receipt = st.apply_card(who, pos, key)?;
            if let Some(tx) = use_tx {
                tx.commit();
            }
            return Ok(receipt);
        }
        if let Some(done) =
            super::super::fishing::hook(st, &views, player, (pos, face, look), expect_rev)?
        {
            // 有些右键会改到点中区块之外（区域封存盘），写到的区块都要有编辑权。
            let written = match &done {
                super::super::fishing::Used::Commit(p) => Some(&p.outcome.stages.terrain),
                super::super::fishing::Used::Move(m) => Some(&m.0.outcome.stages.terrain),
                super::super::fishing::Used::Quiet(_) => None,
            };
            if let Some(terrain) = written {
                super::super::exec_act_commit::may_write(st, ticket, terrain)?;
            }
            let receipt = done.finish(st, who, cmd)?;
            if let Some(tx) = use_tx {
                tx.commit();
            }
            return Ok(receipt);
        }
        let now_ms = st.world.now_ms();
        if let Some(p) = super::super::hand_use::base_farming::plan_use_any(
            st, &views, player, pos, expect_rev, now_ms,
        )? {
            let receipt = super::super::exec_act_commit::commit(st, who, cmd, p)?;
            if let Some(tx) = use_tx {
                tx.commit();
            }
            return Ok(receipt);
        }
        if let Some(p) =
            super::super::husbandry::plan::plan_use(st, &views, player, pos, expect_rev, now_ms)?
        {
            let receipt = super::super::exec_act_commit::commit(st, who, cmd, p)?;
            if let Some(tx) = use_tx {
                tx.commit();
            }
            return Ok(receipt);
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
    let mut dig = st.life.dig.get(&player.0).copied().unwrap_or_default();
    let world = mw_actions::enchant::DigWorld {
        seed: st.server.world_seed,
        now_ms: req.now_ms,
        recipes: st.players.recipes.clone(),
    };
    let tuning =
        super::super::exec_act_commit::tune(&views, player.0, &req.action, &world, &mut dig);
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
    let break_hook = hooks::on_break(st, (&views, &terrain), &req, tuning.as_ref(), &mut outcome)?;
    // 玩法包接管了点中格时不连锁。
    let extended = match (&picked, req.action.clone()) {
        (Some(p), Action::Break { pos, face }) if break_hook.taken.is_none() => {
            let ask = mw_actions::chain::Request {
                player: player.0,
                origin: pos,
                face,
                cells: &p.cells,
                spent: tuning.as_ref().map(|t| t.wear()),
                world: &world,
            };
            mw_actions::chain::extend(&views, ask, &mut dig, &mut outcome.stages)
        }
        _ => Vec::new(),
    };
    super::super::srv_cmd::gamerule::filter_tile_drops(st, &req.action, &mut outcome);
    super::super::exec_act_commit::may_write(st, ticket, &outcome.stages.terrain)?;
    if matches!(req.action, Action::UseBlock { .. }) {
        let placed: Vec<_> = outcome.stages.terrain.iter().collect();
        st.gate_charges(player, &placed)?;
        st.ensure_unoccupied(player, &placed)?;
        let table = &st.catalog.block_table;
        st.chests
            .create_placed(table, &placed, &mut outcome.stages.containers)?;
    }
    let (extra, effects) = break_hook
        .taken
        .map_or((None, None), |(lines, fx)| (lines, Some(fx)));
    let parts = (chunk, outcome.stages, outcome.handoff);
    let receipt = commit_stages(st, who, cmd, parts, extra)?;
    if let Some(p) = &picked {
        chain::settle(st, player, p, &extended);
    }
    if let Some(effects) = effects {
        effects.finish(st)?;
    }
    if let Some(tx) = use_tx {
        tx.commit();
    }
    if let Some(tx) = break_hook.tx {
        tx.commit();
    }
    if tuning.is_some() {
        st.life.dig.insert(player.0, dig);
        *dug = tuning;
    }
    Ok(receipt)
}
