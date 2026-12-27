//! 量子机上报任务书。工厂归全服，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::QuantumDone;

/// 四类题的计数键，与规则里的顺序一致。
const TASKS: [&str; 4] = [
    "quantum:ratio",
    "quantum:route",
    "quantum:schedule",
    "quantum:topic",
];

/// 收各维度量子机的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = vec![take(st)];
    for dim in st.extra_dims() {
        all.push(st.in_dim(&dim, take)?);
    }
    for (i, key) in TASKS.into_iter().enumerate() {
        signal_online(st, key, all.iter().map(|d| d.tasks[i]).sum());
    }
    let sum = |f: fn(&QuantumDone) -> u32| all.iter().map(f).sum();
    signal_online(st, "quantum:special", sum(|d| d.special));
    signal_online(st, "quantum:calibrated", sum(|d| d.calibrated));
    signal_online(st, "quantum:whole", sum(|d| d.whole));
    Ok(())
}

fn take(st: &mut AuthorityState) -> QuantumDone {
    let factory = st.factory.as_mut();
    factory.map_or_else(QuantumDone::default, |f| f.take_quantum_done())
}
