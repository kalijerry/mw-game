//! 全厂统筹上报任务书：总单做完、最慢的一环断了货自动补产。工厂归全服，在线的每支队伍都记。

use super::watch::signal_online;
use super::AuthorityState;
use anyhow::Result;

/// 每做完一张玩家下的总单报一次。
const ORDER: &str = "works:order_done";
/// 一张总单里第一次给最慢的一环补产时报一次。
const BOOST: &str = "works:bottleneck";

/// 收各维度统筹台的进展。
pub(super) fn progress(st: &mut AuthorityState) -> Result<()> {
    let (mut orders, mut boosts) = take(st);
    for dim in st.extra_dims() {
        let (o, b) = st.in_dim(&dim, take)?;
        orders += o;
        boosts += b;
    }
    signal_online(st, ORDER, orders);
    signal_online(st, BOOST, boosts);
    Ok(())
}

fn take(st: &mut AuthorityState) -> (u32, u32) {
    let factory = st.factory.as_mut();
    factory.map_or((0, 0), |f| f.take_works_milestones())
}
