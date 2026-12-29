//! 维度门掉落物跨维传递与目标侧限时加载票授予。
//!
//! - 物品穿过维度门时，先核验目标维度已挂载且未达掉落上限，再原子移除源维并写入目标维，
//!   严禁吞物或复制；
//! - 无论玩家还是物品穿过维度门，均在目标侧授予可配限时、受配额封顶的加载票，
//!   保障远距跨维农场与自动铁路短时不停转。

use super::block_name_at;
use super::dims::{cinder_rift_id, overworld_id, void_sanctum_id};
use crate::authority::death_scatter::DROP_CAP;
use crate::authority::handoff::Ledger;
use crate::authority::load_tickets::portal::PortalTicketConfig;
use crate::authority::state::AuthorityState;
use crate::authority::writers;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    BLOCK_CINDER_PORTAL, BLOCK_RETURN_PORTAL, BLOCK_SANCTUM_PORTAL, CINDER_RIFT_DIM, OVERWORLD_DIM,
    VOID_ARENA_CENTER, VOID_SANCTUM_DIM,
};
use mw_mod_drops::{DropsSnapshot, DropsStage, DROPS_ID};
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;
use mw_worldgen::mainline::CINDER_RIFT_SPAWN;

/// 为穿过维度门抵达 `target` 维 `pos` 的实体或掉落物授予限时加载票，并尝试挂载目标区块。
pub(super) fn grant_portal_arrival_ticket(
    st: &mut AuthorityState,
    target: &DimensionId,
    pos: [f64; 3],
    now_ms: u64,
) -> Result<()> {
    let cell = BlockPos::new(
        pos[0].floor() as Coord,
        pos[1].floor() as Coord,
        pos[2].floor() as Coord,
    );
    let center = cell.chunk();
    let cfg = PortalTicketConfig::default();
    let _ = st.in_dim(target, |s| {
        let ticket = s.load_tickets.grant_portal_ticket(center, now_ms, cfg)?;
        s.sync_forced_sim_chunks();
        if let Some(t) = ticket {
            if s.has_chunk_loader() {
                let chunks = t.try_chunks()?;
                let _ = s.ensure_resident_many(&chunks)?;
            }
        }
        Ok::<_, anyhow::Error>(())
    });
    Ok(())
}

/// 扫描当前维度进入传送门的掉落物，守恒传送至目标维度并授予目标侧限时加载票。
pub(super) fn step_portal_drops(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    let Some((src_rev, snap)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
        return Ok(());
    };
    if snap.drops.is_empty() || !st.catalog.explicit_items {
        return Ok(());
    }
    let cur_dim = st.route.cur_dim.as_str().to_owned();
    let mut moves = Vec::new();
    for drop in &snap.drops {
        let loc = snap.location_of(drop.id);
        // 仅转移当前维度外层空间且未带附加数据的物品，冷却期内跳过避免刚抵达就往返。
        if loc.dim != cur_dim || loc.space.is_some() || drop.data != 0 || drop.delay > 0.0 {
            continue;
        }
        let cell = [
            drop.pos[0].floor() as Coord,
            drop.pos[1].floor() as Coord,
            drop.pos[2].floor() as Coord,
        ];
        let Some(block) = block_name_at(st, cell) else {
            continue;
        };
        let Some((target, landing)) = portal_target(st, &cur_dim, &block) else {
            continue;
        };
        if !st.route.dims.is_mounted(&target) {
            continue;
        }
        if st.catalog.items.names().get(drop.item as usize).is_none() {
            continue;
        }
        moves.push((drop.id, drop.item, drop.count, target, landing));
    }
    if moves.is_empty() {
        return Ok(());
    }
    let mut next_rev = src_rev;
    for (id, item_idx, count, target, landing) in moves {
        let has_room = st
            .in_dim(&target, |s| {
                s.world
                    .snapshot_of::<DropsSnapshot>(DROPS_ID)
                    .is_some_and(|(_, dst)| dst.drop_count < DROP_CAP)
            })
            .unwrap_or(false);
        if !has_room {
            continue;
        }
        let mut take_stage = DropsStage::default();
        take_stage.set_remaining_for_test(id, 0);
        if Stage::is_empty(&take_stage) {
            continue;
        }
        let take_payload = take_stage.encode();
        let src_op = next_rev + 1;
        let who = (
            PlayerId(writers::PORTAL_DROPS),
            OpId(src_op),
            now_ms,
            Digest(0),
        );
        let part = st.world_part(DROPS_ID, (writers::PORTAL_DROPS, src_op), &take_payload);
        let logged = st.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        if let Err(e) = st.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: writers::PORTAL_DROPS,
            op: src_op,
            expected_revision: next_rev,
            payload: take_payload,
        }) {
            st.void_logged(logged, who.0, who.1, now_ms);
            return Err(anyhow!("portal drop remove failed: {e:?}"));
        }
        next_rev += 1;

        let mm = landing.map(|v| (v * 1_000.0).floor() as i64);
        let spawn_line = format!(
            "spawn_in {} {} {} 0 0 0 {} {} 2000 {} 0 world",
            mm[0],
            mm[1],
            mm[2],
            item_idx,
            count,
            target.as_str()
        );
        let spawn_res = st.in_dim(&target, |s| -> Result<()> {
            let dst_rev = s.world.revision(DROPS_ID).unwrap_or(0);
            let dst_op = dst_rev + 1;
            let payload = spawn_line.into_bytes();
            s.world
                .submit(RawCmd {
                    target: DROPS_ID.into(),
                    player: writers::PORTAL_DROPS,
                    op: dst_op,
                    expected_revision: dst_rev,
                    payload,
                })
                .map_err(|e| anyhow!("portal drop spawn failed: {e:?}"))?;
            Ok(())
        });
        if matches!(spawn_res, Ok(Ok(()))) {
            grant_portal_arrival_ticket(st, &target, landing, now_ms)?;
        }
    }
    Ok(())
}

fn portal_target(
    st: &AuthorityState,
    cur_dim: &str,
    block: &str,
) -> Option<(DimensionId, [f64; 3])> {
    match (block, cur_dim) {
        (BLOCK_CINDER_PORTAL, OVERWORLD_DIM) => Some((
            cinder_rift_id().ok()?,
            [
                CINDER_RIFT_SPAWN[0] as f64 + 0.5,
                CINDER_RIFT_SPAWN[1] as f64 + 1.0,
                CINDER_RIFT_SPAWN[2] as f64 + 0.5,
            ],
        )),
        (BLOCK_CINDER_PORTAL, CINDER_RIFT_DIM) => Some((overworld_id().ok()?, home_pos(st))),
        (BLOCK_SANCTUM_PORTAL, OVERWORLD_DIM) => Some((
            void_sanctum_id().ok()?,
            [
                VOID_ARENA_CENTER[0] as f64 + 0.5,
                VOID_ARENA_CENTER[1] as f64 + 1.0,
                VOID_ARENA_CENTER[2] as f64 + 0.5,
            ],
        )),
        (BLOCK_RETURN_PORTAL, VOID_SANCTUM_DIM) => Some((overworld_id().ok()?, home_pos(st))),
        _ => None,
    }
}

fn home_pos(st: &AuthorityState) -> [f64; 3] {
    let spawn = st.server.spawn.unwrap_or([0, 70, 0]);
    [
        spawn[0] as f64 + 0.5,
        spawn[1] as f64 + 1.0,
        spawn[2] as f64 + 0.5,
    ]
}
