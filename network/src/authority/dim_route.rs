//! 请求按维度进入模拟实例的路由辅助。

use super::srv_cmd::ServerCommand;
use super::state::{refresh_publications, AuthorityState};
use anyhow::Result;

/// 一条服务端命令从哪个维度执行。作用于指定玩家的要进出对方的维度，从主维度出发。
pub(super) fn command_dim(
    st: &AuthorityState,
    ticket: &[u8; 32],
    cmd: &ServerCommand,
) -> mw_worldgen::dimension::DimensionId {
    match cmd {
        ServerCommand::For { .. } | ServerCommand::TpTo { .. } => {
            mw_worldgen::dimension::DimensionId::main()
        }
        _ => issuer_dim(st, ticket),
    }
}

/// 服务端命令作用在发令玩家当前所在维度；没有实例的维度退回主维度（`/dim` 本身只改玩家）。
pub(super) fn issuer_dim(
    st: &AuthorityState,
    ticket: &[u8; 32],
) -> mw_worldgen::dimension::DimensionId {
    let current = st
        .grants
        .authorize_any(ticket)
        .map(|(player, _)| st.dims.current(player).dim);
    match current {
        Some(dim) if st.extra_dims().contains(&dim) => dim,
        _ => mw_worldgen::dimension::DimensionId::main(),
    }
}

/// 额外维度各自推进一步并刷新发布。
pub(super) fn tick_extra(st: &mut AuthorityState) -> Result<()> {
    for dim in st.extra_dims() {
        st.in_dim(&dim, |st| {
            st.tick_load_tickets();
            st.step_world()
                .map(|_| st.reconcile_residency())
                .and_then(|_| st.step_wildlife())
                .and_then(|_| st.step_nature())
                .and_then(|_| st.step_fleet())
                .and_then(|_| st.step_passengers())
                .and_then(|_| st.step_circuit())
                .and_then(|_| st.step_factory())
                .and_then(|_| st.step_farm())
                .and_then(|_| st.step_husbandry())
                .and_then(|_| st.step_combat())
                .and_then(|_| super::mainline::step_mainline(st))
                .and_then(|_| st.step_packs())
                .and_then(|_| st.step_hoppers())
                .and_then(|_| refresh_publications(st).map(|_| ()))
        })??;
    }
    Ok(())
}
