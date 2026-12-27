//! 园区管廊上报任务书。管廊归全服，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::PARK_SIGNALS;

/// 收各维度管廊的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = take(st);
    for dim in st.extra_dims() {
        all.extend(st.in_dim(&dim, take)?);
    }
    all.sort_unstable();
    all.dedup();
    for key in all {
        let named = |s: &&str| s.strip_prefix("park:") == Some(key);
        if let Some(signal) = PARK_SIGNALS.into_iter().find(named) {
            signal_online(st, signal, 1);
        }
    }
    Ok(())
}

fn take(st: &mut AuthorityState) -> Vec<&'static str> {
    let factory = st.factory.as_mut();
    factory.map_or_else(Vec::new, |f| f.take_park_milestones())
}
