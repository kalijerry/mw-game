//! 库网下单做完时上报 `vault:order_done`，记给下单人的队伍。

use super::watch::record;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_packs::quests::Event;
use mw_session::PlayerId;

const SIGNAL: &str = "vault:order_done";

/// 一次库网写命令成功后调用；`before` 是提交前的下一个订单号。
pub(in crate::authority) fn placed(st: &mut AuthorityState, player: PlayerId, before: u64) {
    let Some(factory) = st.factory.as_ref() else {
        return;
    };
    let dim = st.route.cur_dim.as_str().to_owned();
    for id in before..factory.vault_next_order() {
        st.story.quest.orders.insert((dim.clone(), id), player);
    }
}

/// 收各维度做完的订单。
pub(super) fn finished(st: &mut AuthorityState) -> Result<()> {
    let mut done = take(st);
    for dim in st.extra_dims() {
        done.extend(st.in_dim(&dim, take)?);
    }
    for key in done {
        if let Some(player) = st.story.quest.orders.remove(&key) {
            record(st, player, Event::Signal(SIGNAL, 1));
        }
    }
    Ok(())
}

fn take(st: &mut AuthorityState) -> Vec<(String, u64)> {
    let dim = st.route.cur_dim.as_str().to_owned();
    let ids = st.factory.as_mut().map(|f| f.take_finished_orders());
    let ids = ids.unwrap_or_default().into_iter();
    ids.map(|id| (dim.clone(), id)).collect()
}
