//! 工程合同上报任务书：签约、送样、分期验收和办结。合同归全服，在线的每支队伍都记。

use super::gate::everyone;
use super::AuthorityState;
use anyhow::Result;
use mw_factory_host::CONTRACT_SIGNALS;

/// 收各维度合同的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let mut all = take(st);
    for dim in st.extra_dims() {
        all.extend(st.in_dim(&dim, take)?);
    }
    let signals: Vec<(&'static str, u32)> = all
        .iter()
        .filter_map(|key| {
            let named = |s: &&str| s.strip_prefix("contract:") == Some(key.as_str());
            Some((CONTRACT_SIGNALS.into_iter().find(named)?, 1))
        })
        .collect();
    everyone(st, &signals);
    Ok(())
}

fn take(st: &mut AuthorityState) -> Vec<String> {
    let factory = st.factory.as_mut();
    factory.map_or_else(Vec::new, |f| f.take_contract_milestones())
}
