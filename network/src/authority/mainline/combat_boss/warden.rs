//! 界核守卫挨打的结算：近战和箭走同一份账。

use super::super::combat_step::{broadcast_dim_notice, sync_crystals};
use super::super::ledger;
use super::{give, prepare_hit};
use crate::authority::command::CommandReceipt;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers::MAINLINE;
use anyhow::{bail, Result};
use mw_journal::Handoff;
use mw_mainline::{portal_pit_cells, BLOCK_RETURN_PORTAL, ITEM_SANCTUM_TROPHY, VOID_ARENA_CENTER};
use mw_runtime::{ActorPose, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;
use std::collections::BTreeSet;

pub(super) fn attack_warden(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let (pose, raw) = prepare_hit(st, ticket, player, now, actor_id)?;
    settle_warden(st, (Ledger::Command, who), player, actor_id, pose, raw)
}

/// 箭射中首领：和近战走同一份结算，记成服务端事件。
#[cfg_attr(not(feature = "combat"), allow(dead_code))]
pub(in crate::authority) fn shoot_warden(
    st: &mut AuthorityState,
    player: PlayerId,
    actor_id: u64,
    damage: u32,
) -> Result<()> {
    let Some(rec) = st.wildlife.actor_record(actor_id) else {
        return Ok(());
    };
    let who = (
        PlayerId(MAINLINE),
        OpId(st.story.mainline.rev + 1),
        st.world.now_ms(),
        Digest(0),
    );
    settle_warden(
        st,
        (Ledger::Server, who),
        player,
        actor_id,
        rec.pose,
        damage,
    )?;
    Ok(())
}

fn settle_warden(
    st: &mut AuthorityState,
    (book, who): (Ledger, (PlayerId, OpId, u64, Digest)),
    player: PlayerId,
    actor_id: u64,
    pose: ActorPose,
    raw: u32,
) -> Result<CommandReceipt> {
    let (writer, op, now, _) = who;
    sync_crystals(st)?;
    let mut next_ledger = st.story.mainline.ledger.clone();
    let Some(mut warden) = next_ledger.warden else {
        bail!("sanctum warden state missing");
    };
    let hit = warden.apply_hit(raw);
    next_ledger.warden = Some(warden);
    let chunk = crate::coords::chunk_of_mm(pose.pos_mm);
    let (mut terrain_payload, mut touched, mut trophy_stage) = (None, BTreeSet::new(), None);
    let mut added = 0u64;
    if hit.defeated {
        let out = next_ledger.record_warden_defeat_for(player.0 != 0);
        if out.grant_trophy {
            trophy_stage = Some(st.players.plan_all(
                player,
                vec![give(ITEM_SANCTUM_TROPHY, 1), give("echo_shard", 2)],
            )?);
        }
        if out.open_return_portal {
            let mut lines = Vec::with_capacity(9);
            for cell in portal_pit_cells(VOID_ARENA_CENTER) {
                touched.insert(BlockPos::new(cell[0], cell[1], cell[2]).chunk());
                lines.push(format!(
                    "place {} {} {} {BLOCK_RETURN_PORTAL}",
                    cell[0], cell[1], cell[2]
                ));
                added += 1;
            }
            terrain_payload = Some(lines.join("\n").into_bytes());
        }
    }
    let placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk,
        revision: u64::from(hit.remaining_hp),
        placements: placements + added,
    };
    let mut parts = vec![st.story.mainline.part(&next_ledger)?];
    if let Some(stage) = trophy_stage.as_ref() {
        parts.extend(st.player_part(player, stage));
    }
    if let Some(payload) = terrain_payload.as_ref() {
        parts.push(st.world_part(TERRAIN_ID, (writer.0, op.0), payload));
    }
    let logged = st.log_parts(book, who, Handoff::None, parts, &receipt.encode())?;
    if let Some(payload) = terrain_payload {
        let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        if let Err(e) = st.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: writer.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            st.void_logged(logged, writer, op, now);
            bail!("return portal submit failed: {e:?}");
        }
    }
    if let Some(stage) = trophy_stage {
        st.players.commit_player(player, stage, st.world.now_ms());
    }
    ledger::apply(&mut st.story.mainline, next_ledger);
    for cc in touched {
        st.mark_chunk_dirty(cc);
    }
    if hit.entered_phase2 {
        broadcast_dim_notice(st, "界核守卫进入二阶段：攻击速度与伤害大幅提升！");
    }
    if hit.defeated {
        st.wildlife.kill(actor_id);
        if player.0 != 0 {
            crate::authority::quest::advancements::record_event(
                st,
                player,
                mw_packs::quests::AdvEvent::Signal("mainline:warden_defeated", 1),
            );
            let _ = st
                .online
                .chat
                .tell(player, "归途星门已开启！再战炽隙守卫可取得界鸣片。".into());
        }
    } else {
        st.wildlife.mark_hurt(actor_id);
    }
    Ok(receipt)
}
