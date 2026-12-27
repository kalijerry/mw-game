//! 分级压制和约束烧结上报任务书。工厂归全服，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::DenseDone;

/// 从一份进展里数出一项。
type Count = fn(&DenseDone) -> u32;

/// 每个计数键和它数的东西。
const COUNTS: [(&str, Count); 11] = [
    ("dense:slow", |d| d.pressed[0]),
    ("dense:fast", |d| d.pressed[1]),
    ("dense:ordinary", |d| d.ordinary),
    ("dense:unrelieved", |d| d.unrelieved),
    ("dense:cracked", |d| d.cracked),
    ("dense:storage", |d| d.cores[0]),
    ("dense:bearing", |d| d.cores[1]),
    ("dense:thermal", |d| d.cores[2]),
    ("dense:clean", |d| d.clean),
    ("dense:repressed", |d| d.repressed),
    ("dense:realigned", |d| d.realigned),
];

/// 收各维度两种设备的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = vec![take(st)];
    for dim in st.extra_dims() {
        all.push(st.in_dim(&dim, take)?);
    }
    for (key, count) in COUNTS {
        signal_online(st, key, all.iter().map(count).sum());
    }
    Ok(())
}

fn take(st: &mut AuthorityState) -> DenseDone {
    let factory = st.factory.as_mut();
    factory.map_or_else(DenseDone::default, |f| f.take_dense_done())
}
