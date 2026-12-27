//! 重核热线上报任务书。工厂归全服，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::HotMilestones;

/// 收各维度热线的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = vec![take(st)];
    for dim in st.extra_dims() {
        all.push(st.in_dim(&dim, take)?);
    }
    let sum = |f: fn(&HotMilestones) -> u32| all.iter().map(f).sum();
    signal_online(st, "hot_line:shot", sum(|m| m.shots));
    signal_online(st, "hot_line:thick", sum(|m| m.thick));
    signal_online(st, "hot_line:long", sum(|m| m.long));
    signal_online(st, "hot_line:split", sum(|m| m.splits));
    signal_online(st, "hot_line:latched", sum(|m| m.latched));
    signal_online(st, "hot_line:fixed", sum(|m| m.fixed));
    Ok(())
}

fn take(st: &mut AuthorityState) -> HotMilestones {
    let factory = st.factory.as_mut();
    factory.map_or_else(HotMilestones::default, |f| f.take_hot_line_milestones())
}
