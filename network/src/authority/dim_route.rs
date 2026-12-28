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
        .map(|(player, _)| st.route.dims.current(player).dim);
    match current {
        Some(dim) if st.extra_dims().contains(&dim) => dim,
        _ => mw_worldgen::dimension::DimensionId::main(),
    }
}

/// 额外维度各自走统一的 [`super::tick::step_dimension`] 推进一步。
pub(super) fn tick_extra(st: &mut AuthorityState) -> Result<()> {
    for dim in st.extra_dims() {
        st.in_dim(&dim, super::tick::step_dimension)??;
    }
    Ok(())
}

/// 刷新所有额外维度的场景发布缓存。
pub(super) fn refresh_extra(st: &mut AuthorityState) -> Result<()> {
    for dim in st.extra_dims() {
        st.in_dim(&dim, |st| refresh_publications(st).map(|_| ()))??;
    }
    Ok(())
}
