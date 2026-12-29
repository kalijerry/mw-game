//! 维度门掉落物跨维传递与目标侧限时加载票授予。
//!
//! - 物品穿过维度门时，先核验目标维度已挂载且未达掉落上限，再原子移除源维并写入目标维，
//!   严禁吞物或复制；
//! - 无论玩家还是物品穿过维度门，均在目标侧授予可配限时、受配额封顶的加载票，
//!   保障远距跨维农场与自动铁路短时不停转。

use super::block_name_at;
use super::dims::{cinder_rift_id, overworld_id, void_sanctum_id};
use crate::authority::act_views::DropsSnap;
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
use mw_mod_drops::{
    DropStack, DropsDomain, DropsSnapshot, DropsStage, Plan, DEFAULT_FRAME, DROPS_ID,
};
use mw_runtime::action::{Domain, ResKey, Stage};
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
    if !pos.iter().all(|v| v.is_finite()) {
        return Ok(());
    }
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

/// 扫描当前维度进入传送门的掉落物，双端落日志且先写入目标维再移除源维，严禁吞物或复制。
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
        if !drop.pos.iter().all(|v| v.is_finite()) {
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
        if target.as_str() == cur_dim
            || !landing.iter().all(|v| v.is_finite())
            || !st.route.dims.is_mounted(&target)
        {
            continue;
        }
        let Some(item_name) = st.catalog.items.names().get(drop.item as usize) else {
            continue;
        };
        moves.push((
            drop.id,
            drop.pos,
            drop.item,
            item_name.clone(),
            drop.count,
            target,
            landing,
        ));
    }
    if moves.is_empty() {
        return Ok(());
    }
    let mut next_rev = src_rev;
    for (id, pos, item_idx, item_name, count, target, landing) in moves {
        let mm = landing.map(|v| (v * 1_000.0).floor() as Coord);
        let spawn_payload = format!(
            "spawn_in {} {} {} 0 0 0 {} {} 2000 {} 0 {}",
            mm[0],
            mm[1],
            mm[2],
            item_idx,
            count,
            target.as_str(),
            DEFAULT_FRAME
        )
        .into_bytes();
        let dst_info = st.in_dim(&target, |s| {
            let dst_rev = s.world.revision(DROPS_ID)?;
            let (_, dst) = s.world.snapshot_of::<DropsSnapshot>(DROPS_ID)?;
            if dst.drop_count >= DROP_CAP {
                return None;
            }
            let dst_op = dst_rev + 1;
            let dst_part = s.world_part(DROPS_ID, (writers::PORTAL_DROPS, dst_op), &spawn_payload);
            Some((dst_rev, dst_op, dst_part))
        });
        let Ok(Some((dst_rev, dst_op, dst_part))) = dst_info else {
            continue;
        };
        let pile = DropStack {
            id,
            pos,
            key: ResKey::plain(item_name),
            count,
            delay_ms: 0,
        };
        let view = DropsSnap::new(Some(pile.clone()), next_rev);
        let plan = Plan::Take {
            id,
            key: pile.key,
            count,
        };
        let mut take_stage = DropsStage::default();
        if DropsDomain::apply(&view, &mut take_stage, &plan).is_err()
            || Stage::is_empty(&take_stage)
        {
            continue;
        }
        let take_payload = take_stage.encode();
        let src_op = next_rev + 1;
        let take_part = st.world_part(DROPS_ID, (writers::PORTAL_DROPS, src_op), &take_payload);
        let who = (
            PlayerId(writers::PORTAL_DROPS),
            OpId(src_op),
            now_ms,
            Digest(0),
        );
        let logged = st.log_parts(
            Ledger::Server,
            who,
            Handoff::None,
            vec![take_part, dst_part],
            &[],
        )?;

        // 先提交目标维度生成：若目标写入失败则作废日志并跳过，源维掉落物保持完整不吞没。
        let spawn_res = st.in_dim(&target, |s| {
            s.world.submit(RawCmd {
                target: DROPS_ID.into(),
                player: writers::PORTAL_DROPS,
                op: dst_op,
                expected_revision: dst_rev,
                payload: spawn_payload,
            })
        });
        if !matches!(spawn_res, Ok(Ok(_))) {
            st.void_logged(logged, who.0, who.1, now_ms);
            continue;
        }

        // 目标维度已落盘成功，再移除源维度；两步均在同一条跨维日志内。
        if let Err(e) = st.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: writers::PORTAL_DROPS,
            op: src_op,
            expected_revision: next_rev,
            payload: take_payload,
        }) {
            return Err(anyhow!(
                "portal drop remove failed after target spawn: {e:?}"
            ));
        }
        next_rev += 1;
        grant_portal_arrival_ticket(st, &target, landing, now_ms)?;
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
