//! 用汲能器从浮礁的能量簇取电：背包里的空电池换成满电池。

use super::super::{handoff::Ledger, state::AuthorityState};
use super::{refuse, CommandReceipt};
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerRead};
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::reef::{Charge, EMPTY_CELL, FULL_CELL, TAP};

/// 右键能量簇：要带汲能器和一节空电池，簇回满了才取得动。
pub(super) fn draw(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
) -> Result<()> {
    let (player, op, now, _) = who;
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap
        .core(player.0)
        .ok_or_else(|| anyhow!("player missing"))?;
    let have = |key: &str| {
        let id = snap.registry().id(key);
        id.map_or(0, |id| core.active().inv.count(id))
    };
    if have(TAP) == 0 {
        return refuse(st, player, "要带着汲能器才能从能量簇取电".into());
    }
    if have(EMPTY_CELL) == 0 {
        return refuse(st, player, "没有空电池可充".into());
    }
    let world_ms = st.world.now_ms();
    let mut charge = *st
        .story
        .voyage
        .clusters
        .get(&pos)
        .unwrap_or(&Charge::full(world_ms));
    if let Err(secs) = charge.draw(world_ms) {
        return refuse(st, player, format!("能量簇还没回满，约 {secs} 秒后再来"));
    }
    let key = |item: &str| mw_runtime::ResKey {
        item: item.into(),
        data: Vec::new(),
    };
    let ops = vec![
        Op::Take {
            key: key(EMPTY_CELL),
            count: 1,
        },
        Op::Give {
            key: key(FULL_CELL),
            count: 1,
        },
    ];
    let stage = st.players.plan_all(player, ops)?;
    let parts = st.player_part(player, &stage).into_iter().collect();
    let receipt = CommandReceipt {
        chunk: mw_world::BlockPos::new(pos[0], pos[1], pos[2]).chunk(),
        revision: 0,
        placements: 0,
    };
    let game = (player, op, world_ms, who.3);
    st.log_parts(
        Ledger::Command,
        game,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    st.players.commit_player(player, stage, now);
    st.story.voyage.clusters.insert(pos, charge);
    Ok(())
}

#[cfg(test)]
mod tests;
