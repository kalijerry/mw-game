//! 执行界面发来的任务书操作：进度和背包改动一起记日志、一起提交，任何一步不成整个不做。

use super::team_key;
use crate::authority::handoff::Ledger as Receipts;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::village::{self, Village};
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
        return st.story.quest.edit(edit);
    }
    let team = team_key(st, player);
    let held = super::watch::inventory(st, player);
    let old = st.story.quest.ledger.team(team);
    let mut next = old.clone();
    let outcome = next
        .execute(
            &st.story.quest.book,
            player.0,
            command,
            |key| held.get(key).copied().unwrap_or(0),
            st.story.quest.clock(),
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
    let mut parts = vec![st.story.quest.part(team, &changes)?];
    parts.extend(st.player_part(player, &stage));
    let paid = (outcome.coins > 0).then(|| pay(st, player, outcome.coins));
    if let Some(village) = &paid {
        parts.push(Part {
            name: village::DOMAIN.to_owned(),
            pre: st.wildlife.village.rev,
            post: village.rev,
            stage: village.encode(),
        });
    }
    let now = st.world.now_ms();
    // 回执留空：这类操作不占任何会话账本里的操作号。
    let who = (player, OpId(st.story.quest.rev + 1), now, Digest(0));
    st.log_parts(Receipts::Server, who, Handoff::None, parts, &[])?;
    if !Stage::is_empty(&stage) {
        st.players.commit_player(player, stage, now);
    }
    if let Some(village) = paid {
        st.wildlife.village = village;
    }
    st.story.quest.apply(team, &changes);
    Ok(())
}

/// 工分进领奖人的村庄钱袋；返回改好的村庄状态，日志写成后才换上。
fn pay(st: &AuthorityState, player: PlayerId, coins: u64) -> Village {
    let mut next = st.wildlife.village.clone();
    let purse = next.purses.entry(player.0).or_default();
    *purse = purse.saturating_add(coins);
    next.rev += 1;
    next
}
