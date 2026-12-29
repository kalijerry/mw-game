//! 每秒一次的巡查：背包持有、所在位置和可重复任务的冷却。

use super::{team_key, watch};
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_packs::quests::Event;
use mw_session::PlayerId;

const EVERY_MS: u64 = 1000;
/// 版本终局任务完成的系统通知：`edition_victory:<完成时的游戏毫秒>`。
const VICTORY_PREFIX: &str = "edition_victory:";

/// 主维度每拍调用一次。
pub(in crate::authority) fn step(st: &mut AuthorityState) -> Result<()> {
    st.story.quest.world_ms = st.world.now_ms();
    let now = st.story.quest.clock();
    if now < st.story.quest.next_step_ms {
        return Ok(());
    }
    st.story.quest.next_step_ms = now + EVERY_MS;
    super::orders::finished(st)?;
    super::gate::progress(st)?;
    super::works::progress(st)?;
    super::hot_line::progress(st)?;
    super::quantum::progress(st)?;
    super::dense_works::progress(st)?;
    super::contract::progress(st)?;
    super::park::progress(st)?;
    let online: Vec<PlayerId> = st.online.active_players.keys().copied().collect();
    for player in online {
        let team = team_key(st, player);
        let held = watch::inventory(st, player);
        let at = st
            .player_feet(player)
            .map(|f| [f[0].floor() as Coord, f[2].floor() as Coord]);
        let dim = st.route.dims.current(player).dim;
        let host = &mut st.story.quest;
        let progress = host.ledger.team_mut(team);
        progress.refresh(&host.book, now);
        progress.observe_held(&host.book, |k| held.get(k).copied().unwrap_or(0), now);
        if let Some(at) = at {
            progress.record(&host.book, Event::At(dim.as_str(), at), now);
        }
        let done = host.goal.as_deref();
        if let Some(at) = done.and_then(|goal| progress.announce(goal, player.0)) {
            st.online
                .chat
                .tell(player, format!("{VICTORY_PREFIX}{at}"))?;
        }
        let world_ms = st.world.now_ms();
        super::advancements::step_player(st, player, world_ms, dim.as_str());
    }
    Ok(())
}
