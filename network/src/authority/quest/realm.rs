//! 六厅共用队伍任务账本。试炼要求到场整批交付，扣料和永久解封同一次提交。
use super::{team_key, AuthorityState, PlayerId};
use crate::authority::command::AuthorityCommand;
use anyhow::{ensure, Result};
use mw_coord::Coord;
use mw_packs::quests::{Command, Progress, QuestState};
use mw_worldgen::realm::zone;

// 旧存档和其他地形在相同坐标可能没有矿厅。
fn has_altar(st: &AuthorityState, n: u8) -> bool {
    let pos = [760 + Coord::from(n) * 16, 25, 5];
    crate::authority::mainline::block_name_at(st, pos).as_deref() == Some("base:realm_gate_core")
}

fn trial(n: u8) -> String {
    format!("machine:realm_trial_{n}")
}

pub(super) fn check_delivery(
    st: &AuthorityState,
    player: PlayerId,
    cmd: &Command,
    next: &Progress,
) -> Result<()> {
    let Command::Submit { quest } = cmd else {
        return Ok(());
    };
    let Some(n) = (1..=6).find(|&n| trial(n) == *quest) else {
        return Ok(());
    };
    let feet = st
        .player_feet(player)
        .map(|p| p.map(|v| v.floor() as Coord));
    ensure!(
        st.route.dims.current(player).dim.as_str() == "base:overworld"
            && feet.and_then(zone) == Some(n)
            && has_altar(st, n),
        "请到对应矿厅交付"
    );
    let q = st.story.quest.book.quest(quest).expect("validated quest");
    ensure!(
        next.state(q) == QuestState::Done,
        "请备齐整批试炼物资再交付"
    );
    Ok(())
}

pub(in crate::authority) fn sealed(
    st: &mut AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) -> bool {
    let (AuthorityCommand::Break { pos, .. } | AuthorityCommand::PlaceBlock { pos, .. }) = cmd
    else {
        return false;
    };
    let Some(n) = zone(*pos) else { return false };
    if st.route.cur_dim.as_str() != "base:overworld" || st.creative(player) || !has_altar(st, n) {
        return false;
    }
    let team = team_key(st, player);
    st.story
        .quest
        .book
        .quest(&trial(n))
        .is_some_and(|q| st.story.quest.ledger.team(team).state(q) != QuestState::Done)
}
