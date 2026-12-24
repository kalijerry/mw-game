//! 实时服只拆出票据。生物请求体沿用分区服务的 MWA3，环境独立使用 MWE1。

pub(super) const LIMIT: usize = 64;
pub(super) const PAGE: usize = 4096;

pub(super) use crate::coords::chunk_of_mm as chunk;

#[derive(Clone)]
pub(in crate::authority) struct Query {
    pub(in crate::authority) ticket: [u8; 32],
    /// 空表示独立的环境请求。即使查询零个区块，MWA3 请求体也包含名称表长度和区块数。
    pub(in crate::authority) body: Vec<u8>,
    /// 生物请求（`MWA3`）所属的维度作用域；环境请求（`MWE1`）是全局的，为空。
    pub(in crate::authority) scope: Option<crate::dimension::DimScope>,
}

impl Query {
    pub(in crate::authority) fn ticket(&self) -> &[u8; 32] {
        &self.ticket
    }

    pub(in crate::authority) fn scope(&self) -> Option<&crate::dimension::DimScope> {
        self.scope.as_ref()
    }
}
