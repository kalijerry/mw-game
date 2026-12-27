//! 执行界面发来的任务书操作：进度和背包改动一起记日志、一起提交，任何一步不成整个不做。

use super::team_key;
use crate::authority::handoff::Ledger as Receipts;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, ensure, Result};
use mw_journal::Handoff;
use mw_mod_player::Op;
use mw_packs::quests::Command;
use mw_runtime::action::{ResKey, Stage};
use mw_session::{Digest, OpId, PlayerId};

pub(super) fn run(st: &mut AuthorityState, player: PlayerId, command: &Command) -> Result<()> {
    if let Command::Edit { edit } = command {
        ensure!(
            super::can_edit(st, player),
            "only the host or an admin can edit quests"
        );
        return st.quest.edit(edit);
    }
    let team = team_key(st, player);
    let held = super::watch::inventory(st, player);
    let old = st.quest.ledger.team(team);
    let mut next = old.clone();
    let outcome = next
        .execute(
            &st.quest.book,
            player.0,
            command,
            |key| held.get(key).copied().unwrap_or(0),
            st.quest.clock(),
        )
        .map_err(|e| anyhow!("quest command refused: {e:?}"))?;
    super::realm::check_delivery(st, player, command, &next)?;
    let plain = |key: &str| ResKey::plain(key.to_owned());
    let mut ops: Vec<Op> = Vec::new();
    for (key, count) in &outcome.take {
        ops.push(Op::Take {
            key: plain(key),
            count: *count,
        });
    }
    for (key, count) in &outcome.give {
        ops.push(Op::Give {
            key: plain(key),
            count: *count,
        });
    }
    if outcome.xp > 0 {
        ops.push(Op::AwardXp { amount: outcome.xp });
    }
    let changes = next.changed_from(&old);
    if changes == Default::default() {
        return Ok(());
    }
    let stage = st.players.plan_all(player, ops)?;
    let mut parts = vec![st.quest.part(team, &changes)?];
    parts.extend(st.player_part(player, &stage));
    let now = st.world.now_ms();
    // 回执留空：这类操作不占任何会话账本里的操作号。
    let who = (player, OpId(st.quest.rev + 1), now, Digest(0));
    st.log_parts(Receipts::Server, who, Handoff::None, parts, &[])?;
    if !Stage::is_empty(&stage) {
        st.players.commit_player(player, stage, now);
    }
    st.quest.apply(team, &changes);
    Ok(())
}
