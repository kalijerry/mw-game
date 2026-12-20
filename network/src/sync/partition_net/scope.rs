//! 分区同步客户端的维度作用域。
use super::PartClient;
use crate::DimTracker;

impl PartClient {
    /// 与同一连接上的其他客户端共用作用域记录：请求带当前作用域，低时代的迟到回复被丢弃。
    pub fn with_dims(mut self, dims: DimTracker) -> Self {
        self.dims = dims;
        self
    }

    pub(super) fn dims(&self) -> &DimTracker {
        &self.dims
    }
}
