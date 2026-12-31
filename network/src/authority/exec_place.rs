//! 放置方块命令：要求玩家持有对应物品并扣一，触达距离以服务端权威位姿为准。
//!
//! 先在玩家副本上核对并暂存扣料，再提交地形（唯一写者，失败时状态未变），最后提交玩家表。
//! 被拒时把“未执行”封存在原操作号下。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::recovery::{Refusal, RefuseRule};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};

pub(in crate::authority) mod whole_cells;
use crate::cells;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::check_reach;
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::PlaceGate;
use mw_runtime::action::ResKey;
use mw_runtime::{Domain, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

/// 已通过票据与会话准入的放置命令。
pub(super) fn run_place(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let placed = hand_placed(st, player, cmd);
    let cmd = placed.as_ref().unwrap_or(cmd);
    match check(st, ticket, player, cmd, now) {
        Ok(take) => submit(st, (player, op, now, digest), cmd, take),
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

/// 生存里手放的矿换成放下的那一种，挖它不带伴生；其余命令返回 `None`。
fn hand_placed(
    st: &AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) -> Option<AuthorityCommand> {
    let AuthorityCommand::PlaceBlock { pos, block } = cmd else {
        return None;
    };
    let creative = st
        .players
        .core(player)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let ore = !creative && mw_sandbox::deposit::is_metal_ore_block(block);
    ore.then(|| AuthorityCommand::PlaceBlock {
        pos: *pos,
        block: format!("{block}{}", mw_sandbox::deposit::PLACED_SUFFIX),
    })
}

/// 核对通过后要提交的东西：扣料、新容器，和整机的占位格。
type Staged = (PlayerStage, ContainersStage, Vec<whole_cells::Part>);

/// 写入前的全部核对，通过则给出玩家扣料差量。不改任何状态。
fn check(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Staged> {
    let AuthorityCommand::PlaceBlock { pos, block } = cmd else {
        return Err(anyhow!("not a place command"));
    };
    let target = cmd.chunk_pos();
    let loaded = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .and_then(|(_, t)| t.chunks.get(&target))
        .map(|chunk| {
            let cell = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
            let old = chunk.get(cell.local());
            Some(old) != st.catalog.block_table.id(block)
                && Some(old) != st.catalog.block_table.id(mw_factory_host::VACUUM_BLOCK)
                && (block != mw_factory_host::VACUUM_BLOCK || old == mw_world::AIR)
        });
    let refuse = |rule| anyhow::Error::from(Refusal::of(rule));
    if !st.catalog.block_names.contains(block) {
        return Err(refuse(RefuseRule::NotPlaceable));
    }
    if st.grants.can_edit(ticket, target).is_none() || !st.claims_allow_edit(player, *pos) {
        return Err(refuse(RefuseRule::NoAccess));
    }
    match loaded {
        None => return Err(refuse(RefuseRule::NotLoaded)),
        Some(false) => return Err(refuse(RefuseRule::SameBlock)),
        Some(true) => {}
    }
    // 整机：其余各格都得空着、能改，否则整台不放。
    let parts = whole_cells::parts(st, *pos, block)?;
    let open = |p: &whole_cells::Part| {
        p.free
            && st
                .grants
                .can_edit(ticket, whole_cells::chunk_of(p.at))
                .is_some()
            && st.claims_allow_edit(player, p.at)
    };
    if !parts.iter().all(open) {
        return Err(refuse(RefuseRule::NoRoom));
    }
    if let Some(id) = st.catalog.block_table.id(block) {
        st.gate_player_charges(player, &[(*pos, id)])?;
        let fill = |p: &whole_cells::Part| Some((p.at, st.catalog.block_table.id(&p.name)?));
        let all: Vec<_> = parts.iter().filter_map(fill).chain([(*pos, id)]).collect();
        st.ensure_unoccupied(player, &all)?;
    }
    if st.chests.containers.locks.get(*pos).is_some() || st.chests.containers.get(*pos).is_some() {
        return Err(refuse(RefuseRule::Occupied));
    }
    st.ensure_player(player, ticket, now)?;
    if st.chests.containers.disposals.get(*pos).is_some() {
        return Err(refuse(RefuseRule::Occupied));
    }
    let snap = st.players.snap_pose(player, st.player_pose(player));
    // 放置需要的物品：方块名对应的物品，物品表里没有（例如空气）则不可放。
    let item = mw_sandbox::mapping::item_for_block(st.players.registry(), block)
        .ok_or_else(|| refuse(RefuseRule::NotPlaceable))?;
    let empty = LocalTerrain::gather(
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?
            .1,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0; 3],
        [-1; 3],
    );
    let (boxes, drops) = (st.chests.snap(&[*pos]), DropsSnap::new(None, 0));
    let views = BaseViews {
        player: &snap,
        terrain: &empty,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let eye = views.eye(player.0).context("player missing")?;
    let reach = views.block_op_reach(player.0);
    check_reach(eye, *pos, reach).map_err(|_| Refusal::cell(eye, *pos, reach))?;
    let creative = views
        .player
        .core(player.0)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item);
    if let Some(why) = locked.filter(|_| !creative) {
        st.notice_blocked(why);
        return Err(refuse(RefuseRule::Locked));
    }
    let held = views.player.core(player.0).and_then(|c| c.active().held());
    let mut stage = PlayerStage::default();
    if !(creative && super::exec_inv::pick::has_pick_payload(st, held, &item)) {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::Take {
                key: ResKey::plain(item),
                count: 1,
            },
        };
        let checked = PlayerDomain::check(&snap, &intent).map_err(anyhow::Error::from)?;
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(anyhow::Error::from)?;
    }
    let mut boxes_stage = ContainersStage::default();
    if mw_mod_containers::lock_slots(block).is_some() {
        boxes_stage.set_access(*pos, Some(mw_mod_containers::Access::placed(player.0)));
    }
    if let Some(id) = st.catalog.block_table.id(block) {
        let p = [(*pos, id)];
        super::exec_inv::pick::create_and_restore(st, player, held, &p, &mut boxes_stage)?;
    }
    Ok((stage, boxes_stage, parts))
}

fn submit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    (take, boxes, fills): Staged,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let mut payload = cmd.to_runtime_payload();
    if !fills.is_empty() {
        let filled = whole_cells::payload(fills.iter().map(|p| (p.at, p.name.as_str())));
        payload = [filled, payload].join(&b'\n');
    }
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    // 回执在提交前就可确定：修订加一，放置计数加一行数。先写进日志，重放后与崩溃前一致。
    let lines = payload.split(|b| *b == b'\n').count() as u64;
    let before = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let expected = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: expected_revision + 1,
        placements: before + lines,
    };
    let mut parts = vec![st.world_part(TERRAIN_ID, (player.0, op.0), &payload)];
    parts.extend(st.player_part(player, &take));
    parts.extend(st.chest_part(&boxes));
    let logged = st
        .log_parts(
            Ledger::Command,
            (player, op, st.world.now_ms(), who.3),
            Handoff::None,
            parts,
            &expected.encode(),
        )
        .inspect_err(|_| {
            st.online.sessions.abort(player, op);
            st.online.sessions.disconnected(player, now);
        })?;
    let res = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    });
    let world_receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.void_logged(logged, player, op, now);
            st.online.sessions.abort(player, op);
            st.online.sessions.disconnected(player, now);
            return Err(anyhow!("command failed: {err:?}"));
        }
    };
    let receipt = parse_receipt(&world_receipt)?;
    debug_assert_eq!(receipt, expected);
    // 地形已写入，玩家扣料对已核对的修订不可失败。
    st.players.commit_stage(take, st.world.now_ms());
    st.dim.chests.commit(boxes, st.dim.world.now_ms());
    if let AuthorityCommand::PlaceBlock { pos, block } = cmd {
        st.track_vacuum_block(*pos, block == mw_factory_host::VACUUM_BLOCK);
        let _ = crate::authority::copper_golem::interact::try_summon_on_place(st, *pos, block)?;
        st.life.xp.mark_placed(*pos, block);
        st.debug.inspect_log.record(
            st.world.now_ms(),
            mw_optrace::history::HistoryTarget::Block(*pos),
            mw_optrace::history::ChangeCause::Player {
                player: player.0,
                op: op.0,
            },
            format!("place {block}"),
        );
    }
    st.online
        .sessions
        .commit(player, op, receipt.encode().to_vec())
        .map_err(|_| anyhow!("session commit failed"))?;
    st.online.sessions.disconnected(player, now);
    if world_receipt.revision > expected_revision {
        for part in &fills {
            st.mark_chunk_dirty(whole_cells::chunk_of(part.at));
        }
        st.mark_chunk_dirty(receipt.chunk);
    }
    Ok(receipt)
}

pub(super) fn parse_receipt(world_receipt: &mw_runtime::Receipt) -> Result<CommandReceipt> {
    let ([x, y, z], placements) = cells::split(&world_receipt.output)?;
    let placements = placements
        .try_into()
        .context("unexpected terrain receipt")?;
    let chunk = ChunkPos::new(x, y, z);
    let placements = u64::from_le_bytes(placements);
    Ok(CommandReceipt {
        chunk,
        revision: world_receipt.revision,
        placements,
    })
}
