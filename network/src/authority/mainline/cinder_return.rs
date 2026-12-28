//! 炽隙维度抵达初始化：原点东侧安全返程裂隙门（含误毁兜底重建与提示）与裂隙堡垒守卫播种。

use super::{block_name_at, combat_boss};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{PortalAxis, PortalFrame, BLOCK_CINDER_PORTAL, BLOCK_RIFT_STONE};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeSet;

/// 炽隙维度原点安全返程门框最小角点（紧邻安全降落点 `[0, 41, 0]` 东侧，避免重生撞门）。
const CINDER_RETURN_ORIGIN: [Coord; 3] = [3, 40, 0];

/// 返程门被误毁并由兜底逻辑重建后发送给在线玩家的提示文案。
const REBUILD_NOTICE: &str = "检测到炽隙返程门缺失或受损，已在安全落点东侧重建返程门，避免滞留。";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortalEnsureResult {
    Intact,
    PlacedInitial,
    Rebuilt,
    Skipped,
}

fn return_portal_frame() -> PortalFrame {
    PortalFrame {
        origin: CINDER_RETURN_ORIGIN,
        axis: PortalAxis::X,
    }
}

/// 根据方块读取回调计算返程门需要补建或修复的格子（返回空表示完整且幂等无需写入）。
fn plan_portal_repair(
    frame: &PortalFrame,
    mut read_block: impl FnMut([Coord; 3]) -> Option<String>,
) -> Vec<([Coord; 3], &'static str)> {
    let (Some(edges), Some(interior)) = (frame.required_edge_cells(), frame.interior_cells())
    else {
        return Vec::new();
    };
    let edges_ok = edges
        .iter()
        .all(|&c| read_block(c).as_deref() == Some(BLOCK_RIFT_STONE));
    let interior_ok = interior
        .iter()
        .all(|&c| read_block(c).as_deref() == Some(BLOCK_CINDER_PORTAL));
    if edges_ok && interior_ok {
        return Vec::new();
    }

    let mut repairs = Vec::new();
    for c in edges {
        if read_block(c).as_deref() != Some(BLOCK_RIFT_STONE) {
            repairs.push((c, BLOCK_RIFT_STONE));
        }
    }
    if let Some(corners) = frame.corner_cells() {
        for c in corners {
            if read_block(c).as_deref() != Some(BLOCK_RIFT_STONE) {
                repairs.push((c, BLOCK_RIFT_STONE));
            }
        }
    }
    for c in interior {
        if read_block(c).as_deref() != Some(BLOCK_CINDER_PORTAL) {
            repairs.push((c, BLOCK_CINDER_PORTAL));
        }
    }
    repairs
}

fn portal_status(was_placed: bool, repair_empty: bool) -> PortalEnsureResult {
    if repair_empty {
        PortalEnsureResult::Intact
    } else if was_placed {
        PortalEnsureResult::Rebuilt
    } else {
        PortalEnsureResult::PlacedInitial
    }
}

fn notify_portal_rebuilt(st: &mut AuthorityState) {
    let players: Vec<PlayerId> = st.online_feet().into_iter().map(|(id, _)| id).collect();
    for player in players {
        let _ = st.online.chat.tell(player, REBUILD_NOTICE.into());
    }
}

/// 抵达炽隙维度时：核对并在缺失/受损时兜底重建安全返程门，同时按需播种裂隙堡垒守卫。
pub(super) fn ensure_cinder_arrival(st: &mut AuthorityState, target: &DimensionId) -> Result<()> {
    if !st.route.dims.is_mounted(target) {
        bail!("cinder_rift dimension not mounted");
    }
    let was_placed = st.story.mainline.cinder_return_placed;
    let need_guards = !st.story.mainline.guards_seeded || st.story.mainline.sentinel_hp.is_empty();
    let (portal_state, seeded) = st.in_dim(target, |st| {
        let portal_state = match place_cinder_return_portal(st, was_placed) {
            Ok(state) => state,
            Err(e) => {
                eprintln!("mw-network: cinder return portal skipped: {e:#}");
                PortalEnsureResult::Skipped
            }
        };
        let did_guards = if need_guards && !st.server.srv_world.peaceful() {
            combat_boss::seed_cinder_guards(st)
        } else {
            false
        };
        (portal_state, did_guards)
    })?;
    match portal_state {
        PortalEnsureResult::Intact | PortalEnsureResult::PlacedInitial => {
            st.story.mainline.cinder_return_placed = true;
        }
        PortalEnsureResult::Rebuilt => {
            st.story.mainline.cinder_return_placed = true;
            notify_portal_rebuilt(st);
        }
        PortalEnsureResult::Skipped => {}
    }
    if seeded {
        st.story.mainline.guards_seeded = true;
    }
    Ok(())
}

/// 在炽隙降落台东侧补建或修复 4×5 安全返程裂隙门（幂等，若门框与门面完整则跳过）。
fn place_cinder_return_portal(
    st: &mut AuthorityState,
    was_placed: bool,
) -> Result<PortalEnsureResult> {
    let frame = return_portal_frame();
    let mut chunks = BTreeSet::new();
    for v in 0..5 {
        for u in 0..4 {
            if let Some(cell) = frame.cell_at(u, v) {
                chunks.insert(BlockPos::new(cell[0], cell[1], cell[2]).chunk());
            }
        }
    }
    for cc in &chunks {
        let _ = st.ensure_resident(*cc);
    }
    let repairs = plan_portal_repair(&frame, |cell| block_name_at(st, cell));
    if repairs.is_empty() {
        return Ok(portal_status(was_placed, true));
    }
    let lines: Vec<String> = repairs
        .iter()
        .map(|(c, block)| format!("place {} {} {} {block}", c[0], c[1], c[2]))
        .collect();
    let payload = lines.join("\n").into_bytes();
    let rev = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let writer = crate::authority::writers::MAINLINE;
    let op = rev + 1;
    let part = st.world_part(TERRAIN_ID, (writer, op), &payload);
    let who = (PlayerId(writer), OpId(op), st.world.now_ms(), Digest(0));
    let logged = st.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
    let sent = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: writer,
        op,
        expected_revision: rev,
        payload,
    });
    if let Err(e) = sent {
        st.void_logged(logged, who.0, who.1, who.2);
        bail!("cinder return portal failed: {e:?}");
    }
    for cc in chunks {
        st.mark_chunk_dirty(cc);
    }
    Ok(portal_status(was_placed, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn return_portal_repair_is_idempotent_and_restores_missing_cells() {
        let frame = return_portal_frame();
        let mut world: BTreeMap<[Coord; 3], String> = BTreeMap::new();

        // 首次进入：全部缺失，生成完整 4×5 框 + 2×3 门面修复计划。
        let first = plan_portal_repair(&frame, |c| world.get(&c).cloned());
        assert_eq!(first.len(), 20);
        assert_eq!(
            portal_status(false, first.is_empty()),
            PortalEnsureResult::PlacedInitial
        );
        for (cell, block) in first {
            world.insert(cell, block.to_owned());
        }

        // 幂等复查：完整时不再产生写入计划。
        let second = plan_portal_repair(&frame, |c| world.get(&c).cloned());
        assert!(second.is_empty());
        assert_eq!(
            portal_status(true, second.is_empty()),
            PortalEnsureResult::Intact
        );

        // 误毁一格门面与一格边框：再次进入时触发兜底重建并仅修复缺失格。
        let broken_interior: [Coord; 3] = frame.interior_cells().unwrap()[0];
        let broken_edge: [Coord; 3] = frame.required_edge_cells().unwrap()[0];
        world.insert(broken_interior, "base:air".to_owned());
        world.insert(broken_edge, "base:air".to_owned());

        let rebuild = plan_portal_repair(&frame, |c| world.get(&c).cloned());
        assert_eq!(rebuild.len(), 2);
        assert!(rebuild.contains(&(broken_interior, BLOCK_CINDER_PORTAL)));
        assert!(rebuild.contains(&(broken_edge, BLOCK_RIFT_STONE)));
        assert_eq!(
            portal_status(true, rebuild.is_empty()),
            PortalEnsureResult::Rebuilt
        );

        for (cell, block) in rebuild {
            world.insert(cell, block.to_owned());
        }
        let after_rebuild = plan_portal_repair(&frame, |c| world.get(&c).cloned());
        assert!(after_rebuild.is_empty());
        assert_eq!(
            portal_status(true, after_rebuild.is_empty()),
            PortalEnsureResult::Intact
        );
    }
}
