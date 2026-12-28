//! 创造模式的成批粘贴：一条命令放下一批方块，不看够不够得着。
//! 每格照常核对授权、领地和占用，放不了的跳过；整机在这里补齐占位格。

use super::super::command::{AuthorityCommand, CommandReceipt};
use super::super::exec_place::whole_cells;
use super::super::handoff::Ledger;
use super::super::state::AuthorityState;
use super::super::terrain::{
    bulk::{encode as encode_edits, group, HOST_WRITER},
    TerrainSnapshot, TERRAIN_ID,
};
use crate::cells;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_player::PlayerRead;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, AIR};
use std::collections::HashSet;

pub(in crate::authority) const TAG: u8 = 33;
/// 一条命令最多带的格数。
const MAX_CELLS: usize = 256;

type Cells = [([Coord; 3], String)];

/// 布局：名字表，首格坐标，再逐格存相对首格的偏移和名字下标。
pub(in crate::authority) fn encode_command(list: &Cells) -> Result<Vec<u8>> {
    ensure!((1..=MAX_CELLS).contains(&list.len()), "bad paste size");
    let mut names: Vec<&str> = list.iter().map(|(_, n)| n.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let mut out = vec![TAG, u8::try_from(names.len()).context("too many names")?];
    for name in &names {
        out.push(u8::try_from(name.len()).context("block name too long")?);
        out.extend_from_slice(name.as_bytes());
    }
    let base = list[0].0;
    cells::put(&mut out, base);
    out.extend_from_slice(&(list.len() as u16).to_le_bytes());
    for (pos, name) in list {
        for axis in 0..3 {
            let delta = i16::try_from(pos[axis] - base[axis]).context("paste too wide")?;
            out.extend_from_slice(&delta.to_le_bytes());
        }
        out.push(names.binary_search(&name.as_str()).unwrap_or(0) as u8);
    }
    ensure!(
        out.len() <= super::super::command::MAX_CMD_LEN,
        "command too large"
    );
    Ok(out)
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    ensure!(input.len() >= n, "truncated paste command");
    let (head, rest) = input.split_at(n);
    *input = rest;
    Ok(head)
}

/// 解 [`encode_command`] 的载荷（不含首字节）。
pub(in crate::authority) fn decode_command(mut input: &[u8]) -> Result<AuthorityCommand> {
    let mut names = Vec::new();
    for _ in 0..take(&mut input, 1)?[0] {
        let len = take(&mut input, 1)?[0] as usize;
        let name = std::str::from_utf8(take(&mut input, len)?)?;
        ensure!(!name.is_empty(), "empty block name");
        names.push(name.to_owned());
    }
    let (base, rest) = cells::split(input)?;
    input = rest;
    let count = u16::from_le_bytes(take(&mut input, 2)?.try_into()?) as usize;
    ensure!((1..=MAX_CELLS).contains(&count), "bad paste size");
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        let raw = take(&mut input, 7)?;
        let mut pos = base;
        for axis in 0..3 {
            let delta = i16::from_le_bytes([raw[axis * 2], raw[axis * 2 + 1]]);
            pos[axis] = pos[axis]
                .checked_add(delta.into())
                .context("paste out of world")?;
        }
        let name = names.get(raw[6] as usize).context("bad name index")?;
        list.push((pos, name.clone()));
    }
    ensure!(input.is_empty(), "trailing paste bytes");
    Ok(AuthorityCommand::PasteBlocks { cells: list })
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    super::super::exec_life::settle(st, who, now, done)
}

/// 这一批里放得下的格子，含整机的占位格。
fn plan(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    list: &Cells,
) -> Result<Vec<([Coord; 3], BlockId)>> {
    let mut taken = HashSet::new();
    let mut sets = Vec::new();
    for (pos, name) in list {
        let Some(id) = st.catalog.block_table.id(name) else {
            continue;
        };
        if id == AIR
            || name == mw_factory_host::VACUUM_BLOCK
            || !st.catalog.block_names.contains(name)
        {
            continue;
        }
        let empty = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .and_then(|(_, t)| {
                let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
                t.chunks.get(&at.chunk()).map(|c| c.get(at.local()) == AIR)
            });
        if empty != Some(true) {
            continue;
        }
        let parts = whole_cells::parts(st, *pos, name)?;
        let whole = parts
            .iter()
            .map(|p| (p.at, p.free))
            .chain([(*pos, true)])
            .all(|(at, free)| {
                free && !taken.contains(&at)
                    && st
                        .grants
                        .can_edit(ticket, whole_cells::chunk_of(at))
                        .is_some()
                    && st.claims_allow_edit(player, at)
                    && st.chests.containers.locks.get(at).is_none()
                    && st.chests.containers.get(at).is_none()
                    && st.chests.containers.disposals.get(at).is_none()
            });
        if !whole || st.gate_charges(player, &[(*pos, id)]).is_err() {
            continue;
        }
        for part in &parts {
            let fill = st
                .catalog
                .block_table
                .id(&part.name)
                .context("占位方块未登记")?;
            taken.insert(part.at);
            sets.push((part.at, fill));
        }
        taken.insert(*pos);
        sets.push((*pos, id));
    }
    Ok(sets)
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let AuthorityCommand::PasteBlocks { cells: list } = cmd else {
        bail!("不是粘贴命令");
    };
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let creative = snap
        .core(player.0)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    ensure!(creative, "只有创造模式能成批粘贴");
    let sets = plan(st, ticket, player, list)?;
    ensure!(!sets.is_empty(), "这一批没有放得下的格子");
    let mut boxes = ContainersStage::default();
    let mut vacant = Vec::new();
    for &(pos, id) in &sets {
        let name = st
            .catalog
            .block_table
            .name(id)
            .unwrap_or_default()
            .to_owned();
        if mw_mod_containers::lock_slots(&name).is_some() {
            boxes.set_access(pos, Some(mw_mod_containers::Access::placed(player.0)));
        }
        vacant.push((pos, name));
    }
    st.chests
        .create_placed(&st.catalog.block_table, &sets, &mut boxes)?;
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let before = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: expected_revision + 1,
        placements: before + sets.len() as u64,
    };
    let edits = group(&sets);
    let writer_op = expected_revision + 1;
    let payload = encode_edits(&edits);
    let mut parts = vec![st.world_part(TERRAIN_ID, (HOST_WRITER, writer_op), &payload)];
    parts.extend(st.chest_part(&boxes));
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let sent = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: HOST_WRITER,
        op: writer_op,
        expected_revision,
        payload,
    });
    if let Err(e) = sent {
        st.void_logged(logged, player, op, now);
        bail!("submit failed: {e:?}");
    }
    st.dim.chests.commit(boxes, st.dim.world.now_ms());
    for (pos, name) in &vacant {
        st.life.xp.mark_placed(*pos, name);
    }
    for &pos in edits.keys() {
        st.mark_chunk_dirty(pos);
    }
    Ok(receipt)
}
