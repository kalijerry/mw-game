//! `/setblock` 的提交：先记交接日志，再改地形和容器。
use super::super::act_terrain::LocalTerrain;
use super::super::exec_place::whole_cells;
use super::super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::super::{handoff::Ledger, state::AuthorityState};
use anyhow::{anyhow, bail, Context, Result};
use mw_coord::{coord, Coord};
use mw_runtime::RawCmd;
use mw_session::{OpId, PlayerId};

pub(super) fn run_setblock(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, mw_session::Digest),
    pos: [Coord; 3],
    block: &str,
) -> Result<ServerCommandReceipt> {
    if !st.claims_allow_edit(who.0, pos) {
        bail!("claim permission denied");
    }
    if st.chests.containers.disposals.get(pos).is_some() {
        bail!("先拆除原弃置点");
    }
    if st.chests.containers.locks.get(pos).is_some() || st.chests.holds_items(pos) {
        bail!("请先拆除原有箱罐");
    }
    let expected_revision = st.world.revision(TERRAIN_ID).context("terrain missing")?;
    let block = super::super::cmd_names::block_name(&st.block_names, block)?;
    st.gate_charge_name(who.0, &block)?;
    // 整机主格连同空着的占位格一起放；被别的东西占着的格子不动。
    let mut fills = whole_cells::parts(st, pos, &block)?;
    fills.retain(|p| p.free && st.claims_allow_edit(who.0, p.at));
    // 床和门换掉一半时另一半一起清掉。
    let mut others = other_halves(st, pos, &block)?;
    others.retain(|&at| st.claims_allow_edit(who.0, at));
    let cells = fills.iter().map(|p| (p.at, p.name.as_str()));
    let cells = cells.chain(others.iter().map(|&at| (at, "base:air")));
    let payload = whole_cells::payload(cells.chain([(pos, block.as_str())]));
    // 管理命令由独立回执表去重。保留零号写者，避免抬高玩家普通编辑的操作号。
    let world_op = expected_revision
        .checked_add(1)
        .context("terrain revision exhausted")?;
    let message = format!("setblock {} {} {} {block}", pos[0], pos[1], pos[2]);
    let chunk_at = mw_world::ChunkPos::new(
        pos[0].div_euclid(coord(mw_world::CHUNK_SIZE)),
        pos[1].div_euclid(coord(mw_world::CHUNK_SIZE)),
        pos[2].div_euclid(coord(mw_world::CHUNK_SIZE)),
    );
    // 回执在提交前就可确定（修订加一、目标区块），写进日志，重放后与崩溃前一致。
    let planned = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: expected_revision + 1,
        chunk: Some(chunk_at),
        message: message.clone(),
    };
    let part = st.world_part(TERRAIN_ID, (0, world_op), &payload);
    // 指令放下的箱子和熔炉同样要有空容器，不然打不开。
    let mut boxes = mw_mod_containers::ContainersStage::default();
    if let Some(id) = st.block_table.id(&block) {
        st.chests
            .create_placed(&st.block_table, &[(pos, id)], &mut boxes)?;
    }
    let mut parts = vec![part];
    parts.extend(st.chest_part(&boxes));
    let logged = st.log_parts(
        Ledger::Server,
        (who.0, who.1, st.world.now_ms(), who.3),
        mw_journal::Handoff::None,
        parts,
        &planned.encode()?,
    )?;
    let world_receipt = st
        .world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: world_op,
            expected_revision,
            payload,
        })
        .map_err(|err| {
            st.void_logged(logged, who.0, who.1, who.2);
            anyhow!("setblock failed: {err:?}")
        })?;
    let chunk = super::super::exec_place::parse_receipt(&world_receipt)?.chunk;
    st.dim.chests.commit(boxes, st.dim.world.now_ms());
    if world_receipt.revision > expected_revision {
        for at in fills.iter().map(|p| p.at).chain(others.iter().copied()) {
            st.mark_chunk_dirty(whole_cells::chunk_of(at));
        }
        st.mark_chunk_dirty(chunk);
        st.track_vacuum_block(pos, block == mw_factory_host::VACUUM_BLOCK);
    }
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: world_receipt.revision,
        chunk: Some(chunk),
        message,
    })
}

/// 把 `pos` 换成 `block` 时，原来那张床或那扇门剩下的另一半在哪些格。
fn other_halves(st: &AuthorityState, pos: [Coord; 3], block: &str) -> Result<Vec<[Coord; 3]>> {
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain missing")?;
    let near = LocalTerrain::gather(
        terrain,
        &st.block_table,
        &st.chunk_revs,
        pos.map(|v| v.saturating_sub(1)),
        pos.map(|v| v.saturating_add(1)),
    );
    let Some(old) = mw_mod_terrain::TerrainRead::block(&near, pos) else {
        return Ok(Vec::new());
    };
    if st.block_table.id(block) == Some(old) {
        return Ok(Vec::new());
    }
    let others = mw_mod_terrain::partner_clears(&near, pos, old)
        .map_err(|r| anyhow!("setblock failed: {r:?}"))?;
    Ok(others.into_iter().map(|(at, _)| at).collect())
}
