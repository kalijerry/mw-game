//! 圣所 4 座正交门座激活：消耗 1 把 `sanctum_key` 并点亮为 `base:sanctum_pedestal_lit`，
//! 集齐 4 座后在同一原子提交内开启中央 3×3 `base:sanctum_portal`。

use super::{check_use_access, is_creative, ledger, next_receipt};
use crate::authority::command::CommandReceipt;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    portal_pit_cells, PedestalOutcome, BLOCK_SANCTUM_PEDESTAL_LIT, BLOCK_SANCTUM_PORTAL,
    ITEM_SANCTUM_KEY,
};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// 处理手持 `sanctum_key` 右键 `base:sanctum_pedestal`。
pub(super) fn light_pedestal(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
) -> Result<CommandReceipt> {
    let (chunk, _) = check_use_access(st, ticket, who, pos)?;
    let (player, op, now, _) = who;
    let anchor = st.story.mainline.anchor();
    let mut next_ledger = st.story.mainline.ledger.clone();
    next_ledger.sanctum_anchor = Some(anchor);
    let outcome = next_ledger.light_pedestal_at(anchor, pos);
    match outcome {
        PedestalOutcome::InvalidTarget => {
            st.online
                .chat
                .tell(player, "该门座不属于主世界终境圣所。".into())?;
            bail!("invalid sanctum pedestal");
        }
        PedestalOutcome::AlreadyLit => {
            st.online.chat.tell(player, "该门座已经点亮。".into())?;
            bail!("pedestal already lit");
        }
        PedestalOutcome::Lit { .. } | PedestalOutcome::PortalOpened { .. } => {}
    }

    let key_stage = if is_creative(st, player) {
        None
    } else {
        Some(st.players.plan(
            player,
            Op::Take {
                key: ResKey::plain(ITEM_SANCTUM_KEY.to_owned()),
                count: 1,
            },
            None,
        )?)
    };

    let mut writes = vec![(pos, BLOCK_SANCTUM_PEDESTAL_LIT)];
    if matches!(outcome, PedestalOutcome::PortalOpened { .. }) {
        for cell in portal_pit_cells(anchor) {
            writes.push((cell, BLOCK_SANCTUM_PORTAL));
        }
    }
    let mut touched = BTreeSet::new();
    let mut lines = Vec::with_capacity(writes.len());
    for (cell, name) in &writes {
        let cc = BlockPos::new(cell[0], cell[1], cell[2]).chunk();
        st.grants
            .can_edit(ticket, cc)
            .ok_or_else(|| anyhow::anyhow!("chunk access denied"))?;
        anyhow::ensure!(
            st.claims_allow_edit(player, *cell),
            "claim permission denied"
        );
        touched.insert(cc);
        lines.push(format!("place {} {} {} {name}", cell[0], cell[1], cell[2]));
    }
    let payload = lines.join("\n").into_bytes();
    let receipt = next_receipt(st, chunk, writes.len() as u64);
    let mut parts = vec![
        st.world_part(TERRAIN_ID, (player.0, op.0), &payload),
        st.story.mainline.part(&next_ledger)?,
    ];
    if let Some(stage) = key_stage.as_ref() {
        parts.extend(st.player_part(player, stage));
    }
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
        bail!("pedestal submit failed: {e:?}");
    }
    if let Some(stage) = key_stage {
        st.players.commit_player(player, stage, now);
    }
    ledger::apply(&mut st.story.mainline, next_ledger);
    for cc in touched {
        st.mark_chunk_dirty(cc);
    }
    match outcome {
        PedestalOutcome::Lit { lit_count } => {
            st.online
                .chat
                .tell(player, format!("已点亮圣所门座（{lit_count}/4）"))?;
        }
        PedestalOutcome::PortalOpened { .. } => {
            st.online
                .chat
                .tell(player, "四座门座已全部点亮，终境圣所传送门开启！".into())?;
        }
        _ => {}
    }
    Ok(receipt)
}
