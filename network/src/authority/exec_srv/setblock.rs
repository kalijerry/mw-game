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
    let block = super::super::cmd_names::block_name(&st.catalog.block_names, block)?;
    st.gate_charge_name(who.0, &block)?;
    let old_id = whole_cells::block_at(st, pos);
    let new_id = st.catalog.block_table.id(&block);
    // 换掉整机主格时清掉它原来的占位格（跳过领地不允许改的）。
    let mut old_fills = whole_cells::clears(st, pos, &block);
    old_fills.retain(|&at| st.claims_allow_edit(who.0, at));
    // 整机主格连同空着（或正要被旧整机让出）的占位格一起放；被别的东西占着的格子不动。
    let mut fills = whole_cells::parts(st, pos, &block)?;
    fills.retain(|p| (p.free || old_fills.contains(&p.at)) && st.claims_allow_edit(who.0, p.at));
    old_fills.retain(|at| !fills.iter().any(|p| p.at == *at));
    // 床和门换掉一半时另一半一起清掉。
    let mut others = other_halves(st, pos, &block)?;
    others.retain(|&at| st.claims_allow_edit(who.0, at));
    let cells = old_fills.iter().map(|&at| (at, "base:air"));
    let cells = cells.chain(fills.iter().map(|p| (p.at, p.name.as_str())));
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
    // 清理旧的空容器并按新方块重建对应类型的空容器，避免箱子换熔炉后打不开。
    let mut boxes = mw_mod_containers::ContainersStage::default();
    stage_container(st, pos, old_id, new_id, &mut boxes)?;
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
        for at in old_fills
            .iter()
            .copied()
            .chain(fills.iter().map(|p| p.at))
            .chain(others.iter().copied())
        {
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

/// 同步更新 `pos` 处的空容器（前面已确认无弃置点、未上锁且为空）。
fn stage_container(
    st: &AuthorityState,
    pos: [Coord; 3],
    old_id: Option<mw_world::BlockId>,
    new_id: Option<mw_world::BlockId>,
    boxes: &mut mw_mod_containers::ContainersStage,
) -> Result<()> {
    if old_id == new_id && st.chests.lookup(pos).0.is_some() {
        return Ok(());
    }
    if let Some(existing) = st.chests.lookup(pos).0 {
        let spec = new_id.and_then(|id| st.catalog.block_table.spec(id));
        let slots = spec
            .as_ref()
            .and_then(|s| mw_mod_containers::lock_slots(&s.name));
        let drawer = spec
            .as_ref()
            .and_then(|s| mw_mod_containers::drawer_spec(&s.name));
        let is_container = spec
            .as_ref()
            .is_some_and(|s| s.container.is_some() || slots.unwrap_or(0) > 0 || drawer.is_some());
        if !is_container {
            boxes.put(pos, mw_mod_containers::Write::Remove);
        } else if spec.as_ref().and_then(|s| s.container)
            == Some(mw_mod_terrain::ContainerKind::Furnace)
        {
            let fresh = !existing.is_furnace();
            if let Some(spec) = &spec {
                st.chests.register_furnace_block(pos, &spec.name);
            }
            if fresh {
                boxes.put(
                    pos,
                    mw_mod_containers::Write::Furnace(vec![None; mw_mod_containers::FURNACE_SLOTS]),
                );
            }
        } else if let Some(drawer) = drawer {
            let word = drawer.cap
                | if drawer.converting {
                    mw_mod_containers::CONVERT_FLAG
                } else {
                    0
                };
            if existing.is_furnace()
                || existing.cap_word() != word
                || existing.slots().len() != drawer.slots
            {
                boxes.create_drawer(pos, drawer);
            }
        } else {
            let want_slots = slots.unwrap_or(mw_mod_containers::CHEST_SLOTS);
            if existing.is_furnace() || existing.cap_word() != 0 {
                bail!("请先拆除原有箱罐");
            }
            if existing.slots().len() != want_slots {
                boxes.put(pos, mw_mod_containers::Write::Image(vec![None; want_slots]));
            }
        }
    } else if let Some(id) = new_id {
        st.chests
            .create_placed(&st.catalog.block_table, &[(pos, id)], boxes)?;
    }
    Ok(())
}

/// 把 `pos` 换成 `block` 时，原来那张床或那扇门剩下的另一半在哪些格。
fn other_halves(st: &AuthorityState, pos: [Coord; 3], block: &str) -> Result<Vec<[Coord; 3]>> {
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain missing")?;
    let near = LocalTerrain::gather(
        terrain,
        &st.catalog.block_table,
        &st.chunk_revs,
        pos.map(|v| v.saturating_sub(1)),
        pos.map(|v| v.saturating_add(1)),
    );
    let Some(old) = mw_mod_terrain::TerrainRead::block(&near, pos) else {
        return Ok(Vec::new());
    };
    if st.catalog.block_table.id(block) == Some(old) {
        return Ok(Vec::new());
    }
    let others = mw_mod_terrain::partner_clears(&near, pos, old)
        .map_err(|r| anyhow!("setblock failed: {r:?}"))?;
    Ok(others.into_iter().map(|(at, _)| at).collect())
}
