//! 地壳萃取塔勘测读取当前维度用于区块生成的同一个加载器。

use super::AuthorityState;
use crate::authority::service::loader::Loader;
use std::sync::Arc;

impl AuthorityState {
    pub(in crate::authority) fn deposit_extractor_loader(&self) -> Option<Arc<Loader>> {
        self.route.loaders.get(&self.route.cur_dim).cloned()
    }
}
