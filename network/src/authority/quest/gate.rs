//! 跃迁门验收和试点火上报任务书。门归全服，和通关通知一样，在线的每支队伍都记。

use super::watch::record;
use super::{team_key, AuthorityState};
use anyhow::Result;
use mw_packs::quests::Event;
use std::collections::BTreeMap;

/// 每验收过一个分段报一次。
const CHECKED: &str = "gate:segment_checked";
/// 每次试点火成功报一次。
const TRIAL: &str = "gate:trial";

/// 收各维度跃迁门的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let (mut checked, mut trials) = take(st);
    for dim in st.extra_dims() {
        let (c, t) = st.in_dim(&dim, take)?;
        checked += c;
        trials += t;
    }
    everyone(st, &[(CHECKED, checked), (TRIAL, trials)]);
    Ok(())
}

/// 给在线的每支队伍各记一遍；次数为 0 的不记。
pub(super) fn everyone(st: &mut AuthorityState, signals: &[(&'static str, u32)]) {
    // 一支队伍有几个人在线也只记一次。
    let online: Vec<_> = st.active_players.keys().copied().collect();
    let teams: BTreeMap<_, _> = (online.into_iter())
        .map(|player| (team_key(st, player), player))
        .collect();
    for &(signal, count) in signals {
        if count > 0 {
            for &player in teams.values() {
                record(st, player, Event::Signal(signal, count));
            }
        }
    }
}

fn take(st: &mut AuthorityState) -> (u32, u32) {
    let factory = st.factory.as_mut();
    factory.map_or((0, 0), |f| f.take_warp_gate_milestones())
}
