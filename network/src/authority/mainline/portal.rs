//! 裂隙门点燃、三类传送门（炽隙/圣所/归途）踏入与右键换维、以及防乒乓冷却。

use super::cinder_return::ensure_cinder_arrival;
use super::dims::{cinder_rift_id, overworld_id, switch_player_dim, void_sanctum_id, DimTransfer};
use super::{block_name_at, check_use_access, combat_boss, ledger, next_receipt};
use crate::authority::command::CommandReceipt;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    find_portal_around, PortalCell, BLOCK_CINDER_PORTAL, BLOCK_RETURN_PORTAL, BLOCK_RIFT_STONE,
    BLOCK_SANCTUM_PORTAL, CINDER_RIFT_DIM, MS_CINDER_PORTAL_LIT, MS_ENTERED_CINDER_RIFT,
    MS_ENTERED_VOID_SANCTUM, OVERWORLD_DIM, VOID_SANCTUM_DIM,
};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// `rift_igniter` 右键 `base:rift_stone`：校验 4×5 框并在内部 2×3 填充 `base:cinder_portal`。
pub(super) fn ignite_cinder_portal(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
    face: u8,
) -> Result<CommandReceipt> {
    let (chunk, _) = check_use_access(st, ticket, who, pos)?;
    let (player, op, now, _) = who;
    let mut candidates = Vec::with_capacity(7);
    if let Some(front) = mw_actions::face_neighbor(pos, face) {
        candidates.push(front);
    }
    for d in [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        candidates.push([pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]]);
    }
    let found = candidates.into_iter().find_map(|target| {
        find_portal_around(target, |cell| match block_name_at(st, cell).as_deref() {
            Some("base:air") => PortalCell::Air,
            Some(BLOCK_RIFT_STONE) => PortalCell::RiftStone,
            Some(BLOCK_CINDER_PORTAL) => PortalCell::PortalFace,
            _ => PortalCell::Other,
        })
    });
    let Some(valid) = found else {
        st.online.chat.tell(
            player,
            "裂隙门框不完整：需要 4×5 裂隙岩框与 2×3 内部空腔".into(),
        )?;
        bail!("invalid rift portal frame");
    };
    if valid.already_lit {
        return Ok(next_receipt(st, chunk, 0));
    }
    let cells = valid
        .frame
        .interior_cells()
        .ok_or_else(|| anyhow::anyhow!("portal coordinate overflow"))?;
    let mut touched = BTreeSet::new();
    let mut lines = Vec::with_capacity(cells.len());
    for cell in cells {
        let cc = BlockPos::new(cell[0], cell[1], cell[2]).chunk();
        st.grants
            .can_edit(ticket, cc)
            .ok_or_else(|| anyhow::anyhow!("chunk access denied"))?;
        anyhow::ensure!(
            st.claims_allow_edit(player, cell),
            "claim permission denied"
        );
        touched.insert(cc);
        lines.push(format!(
            "place {} {} {} {BLOCK_CINDER_PORTAL}",
            cell[0], cell[1], cell[2]
        ));
    }
    let payload = lines.join("\n").into_bytes();
    let receipt = next_receipt(st, chunk, cells.len() as u64);
    let mut next_ledger = st.story.mainline.ledger.clone();
    next_ledger
        .mark_milestone(MS_CINDER_PORTAL_LIT)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let parts = vec![
        st.world_part(TERRAIN_ID, (player.0, op.0), &payload),
        st.story.mainline.part(&next_ledger)?,
    ];
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    if let Err(e) = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    }) {
        st.void_logged(logged, player, op, now);
        bail!("portal ignite submit failed: {e:?}");
    }
    ledger::apply(&mut st.story.mainline, next_ledger);
    for cc in touched {
        st.mark_chunk_dirty(cc);
    }
    Ok(receipt)
}

/// 右键使用三类传送门方块触发安全换维。
pub(super) fn use_portal_block(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
    block: &str,
) -> Result<CommandReceipt> {
    let (chunk, feet) = check_use_access(st, ticket, who, pos)?;
    let now_ms = st.story.mainline.clock();
    let receipt = CommandReceipt {
        chunk,
        revision: 0,
        placements: 0,
    };
    enter_portal(
        st,
        who,
        Ledger::Command,
        &receipt.encode(),
        feet,
        block,
        now_ms,
    )?;
    Ok(receipt)
}

/// 每拍扫描当前维度在线玩家的脚底与腰部方块，踏入三类传送门时自动触发换维。
pub(super) fn step_portals(st: &mut AuthorityState, now_ms: u64) -> Result<()> {
    super::portal_drops::step_portal_drops(st, now_ms)?;
    let online: Vec<(PlayerId, [f64; 3])> = st
        .online_feet()
        .into_iter()
        .filter(|(id, _)| st.route.dims.current(*id).dim == st.route.cur_dim)
        .collect();
    for (player, feet) in online {
        if st.story.mainline.in_portal_cooldown(player, now_ms) {
            continue;
        }
        let f = [
            feet[0].floor() as Coord,
            feet[1].floor() as Coord,
            feet[2].floor() as Coord,
        ];
        let waist = [f[0], f[1].saturating_add(1), f[2]];
        let hit = [f, waist].into_iter().find_map(|cell| {
            let name = block_name_at(st, cell)?;
            matches!(
                name.as_str(),
                BLOCK_CINDER_PORTAL | BLOCK_SANCTUM_PORTAL | BLOCK_RETURN_PORTAL
            )
            .then_some(name)
        });
        let Some(block) = hit else { continue };
        let who = (player, OpId(0), now_ms, Digest(0));
        enter_portal(st, who, Ledger::Server, &[], feet, &block, now_ms)?;
    }
    Ok(())
}

/// 统一执行三类传送门的目标计算、首访初始化与换维提交。
pub(super) fn enter_portal(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    ledger_kind: Ledger,
    receipt: &[u8],
    feet: [f64; 3],
    block: &str,
    now_ms: u64,
) -> Result<()> {
    let player = who.0;
    let is_spectator = st.spectator(player);
    let cur = st.route.cur_dim.as_str().to_owned();
    let mut next_ledger = st.story.mainline.ledger.clone();
    let (target, leave, landing_override, update_story) = match (block, cur.as_str()) {
        (BLOCK_CINDER_PORTAL, OVERWORLD_DIM) => {
            if !is_spectator {
                next_ledger
                    .mark_milestone(MS_ENTERED_CINDER_RIFT)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
            }
            let target = cinder_rift_id()?;
            if !is_spectator {
                ensure_cinder_arrival(st, &target)?;
            }
            (target, Some(feet), None, !is_spectator)
        }
        (BLOCK_CINDER_PORTAL, CINDER_RIFT_DIM) => {
            (overworld_id()?, Some(feet), None, !is_spectator)
        }
        (BLOCK_SANCTUM_PORTAL, OVERWORLD_DIM) => {
            // 击败首领才会开启归途星门。不能让玩家进入既不刷首领、也没有出口的圣所；旁观者可直接穿门观察。
            if !is_spectator
                && st.server.srv_world.peaceful()
                && !next_ledger.warden_spawned
                && !next_ledger.warden_defeated
            {
                let hint = "和平难度下界核守卫不会出现，请切换难度后再进入终境圣所";
                if ledger_kind == Ledger::Command {
                    bail!("{hint}");
                }
                st.story.mainline.set_portal_cooldown(player, now_ms);
                let _ = st.online.chat.tell(player, hint.into());
                return Ok(());
            }
            let target = void_sanctum_id()?;
            if !is_spectator {
                next_ledger
                    .mark_milestone(MS_ENTERED_VOID_SANCTUM)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                combat_boss::ensure_void_arrival(st, &target, &mut next_ledger, now_ms)?;
            }
            (target, Some(feet), None, !is_spectator)
        }
        (BLOCK_RETURN_PORTAL, VOID_SANCTUM_DIM) => {
            if !is_spectator && next_ledger.record_return_victory(now_ms) {
                let _ = st
                    .online
                    .chat
                    .tell(player, "终境主线通关！已返回主世界安全点。".into());
            }
            (
                overworld_id()?,
                None,
                Some(return_home_feet(st, player)),
                !is_spectator,
            )
        }
        _ => return Ok(()),
    };
    let dest = target.clone();
    switch_player_dim(
        st,
        DimTransfer {
            who,
            ledger_kind,
            receipt,
            target,
            leave,
            landing_override,
            mainline_next: update_story.then_some(next_ledger),
            now_ms,
        },
    )?;
    let arrival = landing_override
        .or_else(|| st.players.remembered(player, dest.as_str()))
        .or_else(|| {
            let spawn = st.route.dim_spawns.get(&dest)?;
            Some([0, 1, 2].map(|k| spawn[k] as f64 + if k == 1 { 1.0 } else { 0.5 }))
        })
        .unwrap_or(feet);
    super::portal_drops::grant_portal_arrival_ticket(st, &dest, arrival, now_ms)?;
    Ok(())
}

/// 归途星门返回落点：优先个人重生点，其次主世界出生点。
fn return_home_feet(st: &AuthorityState, player: PlayerId) -> [f64; 3] {
    if let Some(respawn) = st.players.state.core(player.0).and_then(|c| c.respawn) {
        return respawn.pos;
    }
    let spawn = st.server.spawn.unwrap_or([0, 70, 0]);
    [
        spawn[0] as f64 + 0.5,
        spawn[1] as f64,
        spawn[2] as f64 + 0.5,
    ]
}
