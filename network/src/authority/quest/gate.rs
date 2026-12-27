//! 跃迁门验收和试点火上报任务书。门归全服，和通关通知一样，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;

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
    signal_online(st, CHECKED, checked);
    signal_online(st, TRIAL, trials);
    Ok(())
}

fn take(st: &mut AuthorityState) -> (u32, u32) {
    let factory = st.factory.as_mut();
    factory.map_or((0, 0), |f| f.take_warp_gate_milestones())
}
