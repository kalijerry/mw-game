//! 按活跃租期生成只读名单。
use super::*;

pub(super) fn roster_snapshot(st: &mut AuthorityState) -> RosterSnapshot {
    let now = st.started.elapsed().as_millis() as u64;
    st.active_players
        .retain(|_, last| now.saturating_sub(*last) <= ROSTER_TTL_MS);
    let players = st
        .active_players
        .keys()
        .copied()
        .take(MAX_ROSTER_PLAYERS)
        .collect();
    RosterSnapshot {
        revision: st.next_scene_rev.saturating_sub(1),
        players,
    }
}
