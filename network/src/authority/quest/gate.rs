//! 跃迁门工程进展上报任务书。门归全服，和通关通知一样，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::WarpMilestones;

/// 每吊上一个扇区报一次。
const HOISTED: &str = "gate:segment_hoisted";
/// 每单独试过一个扇区报一次。
const CHECKED: &str = "gate:segment_checked";
/// 每次试点火成功报一次。
const TRIAL: &str = "gate:trial";
/// 十二段全部试过、环合上时报一次。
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
            (CALIBRATED, m.closed),
            (IGNITED, m.ignitions),
            (VOYAGE, m.voyages),
        ];
        for (signal, count) in signals {
            signal_online(st, signal, count);
        }
    }
    Ok(())
}

fn take(st: &mut AuthorityState) -> WarpMilestones {
    let factory = st.factory.as_mut();
    factory.map_or_else(Default::default, |f| f.take_warp_gate_milestones())
}
