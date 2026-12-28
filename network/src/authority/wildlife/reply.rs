//! 生物、环境与物理读取请求的应答。
use super::Query;

/// 生物读取在模拟线程上再核对一次作用域：入队之后才发生的换维也使旧请求作废。
pub(in crate::authority) fn reply_for(
    st: &mut crate::authority::state::AuthorityState,
    query: Query,
) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    if let Some(scope) = query.scope() {
        let (player, _) = st
            .grants
            .authorize_any(query.ticket())
            .context("invalid ticket")?;
        st.route
            .dims
            .admit(player, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    }
    // 生物、环境与物理按请求作用域的维度读，没有作用域的读主维度；环境请求按发起人所在维度。
    let dim = match query.scope() {
        Some(scope) => scope.dim.clone(),
        None => crate::authority::dim_route::issuer_dim(st, query.ticket()),
    };
    st.in_dim(&dim, |st| st.dim.wildlife.reply(&st.grants, query))?
}
