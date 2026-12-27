//! 跃迁门工程进展上报任务书。门归全服，和通关通知一样，在线的每支队伍都记。

use super::watch::record;
use super::{team_key, AuthorityState};
use anyhow::Result;
use mw_factory_host::WarpMilestones;
use mw_packs::quests::Event;
use std::collections::BTreeMap;

/// 每吊上一段报一次。
const HOISTED: &str = "gate:segment_hoisted";
/// 每验收过一个分段报一次。
const CHECKED: &str = "gate:segment_checked";
/// 每次试点火成功报一次。
const TRIAL: &str = "gate:trial";
/// 十二扇区全部校准完报一次。
const CALIBRATED: &str = "gate:calibrated";
/// 门点亮时报一次。
const IGNITED: &str = "gate:ignited";
/// 每趟远航回港报一次。
const VOYAGE: &str = "gate:voyage";

/// 收各维度跃迁门的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = vec![take(st)];
    for dim in st.extra_dims() {
        all.push(st.in_dim(&dim, take)?);
    }
    for m in all {
        let signals = [
            (HOISTED, m.hoisted),
            (CHECKED, m.checked),
            (TRIAL, m.trials),
            (CALIBRATED, m.calibrated),
            (IGNITED, m.ignitions),
            (VOYAGE, m.voyages),
        ];
        everyone(st, &signals);
    }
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

fn take(st: &mut AuthorityState) -> WarpMilestones {
    let factory = st.factory.as_mut();
    factory.map_or_else(Default::default, |f| f.take_warp_gate_milestones())
}
