//! 炽隙维度首次抵达初始化：原点东侧安全返程裂隙门与裂隙堡垒守卫播种。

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

/// 首次抵达炽隙维度时：在安全落点旁补一座完整返程门，并在裂隙堡垒播种守卫。
pub(super) fn ensure_cinder_arrival(st: &mut AuthorityState, target: &DimensionId) -> Result<()> {
    if !st.dims.is_mounted(target) {
        bail!("cinder_rift dimension not mounted");
    }
    let need_portal = !st.mainline.cinder_return_placed;
    let need_guards = !st.mainline.guards_seeded || st.mainline.sentinel_hp.is_empty();
    if !need_portal && !need_guards {
        return Ok(());
    }
    let (placed, seeded) = st.in_dim(target, |st| {
        let mut did_portal = false;
        if need_portal {
            match place_cinder_return_portal(st) {
                Ok(()) => did_portal = true,
                Err(e) => eprintln!("mw-network: cinder return portal skipped: {e:#}"),
            }
        }
        let did_guards = if need_guards {
            combat_boss::seed_cinder_guards(st)
        } else {
            false
        };
        (did_portal, did_guards)
    })?;
    if placed {
        st.mainline.cinder_return_placed = true;
    }
    if seeded {
        st.mainline.guards_seeded = true;
    }
    Ok(())
}

/// 在炽隙降落台东侧补建一座 4×5 安全返程裂隙门（幂等，若已有门面则跳过）。
fn place_cinder_return_portal(st: &mut AuthorityState) -> Result<()> {
    let frame = PortalFrame {
        origin: CINDER_RETURN_ORIGIN,
        axis: PortalAxis::X,
    };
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
    let probe = frame.cell_at(1, 1).unwrap_or(CINDER_RETURN_ORIGIN);
    if block_name_at(st, probe).as_deref() == Some(BLOCK_CINDER_PORTAL) {
        return Ok(());
    }
    let mut lines = Vec::new();
    if let Some(edges) = frame.required_edge_cells() {
        for c in edges {
            lines.push(format!(
                "place {} {} {} {BLOCK_RIFT_STONE}",
                c[0], c[1], c[2]
            ));
        }
    }
    if let Some(corners) = frame.corner_cells() {
        for c in corners {
            lines.push(format!(
                "place {} {} {} {BLOCK_RIFT_STONE}",
                c[0], c[1], c[2]
            ));
        }
    }
    if let Some(interior) = frame.interior_cells() {
        for c in interior {
            lines.push(format!(
                "place {} {} {} {BLOCK_CINDER_PORTAL}",
                c[0], c[1], c[2]
            ));
        }
    }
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
    Ok(())
}
