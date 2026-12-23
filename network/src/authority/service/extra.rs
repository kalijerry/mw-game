//! 额外维度给请求线程看的发布缓存与区块来源。模拟线程在运行中新建维度时往里添。

use super::terrain::Loads;
use crate::authority::state::{DimHandle, Pubs};
use mw_runtime::ThreadBudget;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 一个额外维度：发布缓存，和区域模式下的按需载入。
pub(super) type Extra = Arc<(Pubs, Option<Loads>)>;

/// 请求线程与模拟线程共用的额外维度表。
pub(in crate::authority) struct ExtraDims {
    regional: bool,
    map: RwLock<BTreeMap<DimensionId, Extra>>,
}

impl ExtraDims {
    pub(super) fn new(regional: bool) -> Arc<Self> {
        Arc::new(Self {
            regional,
            map: RwLock::default(),
        })
    }

    pub(in crate::authority) fn insert(
        &self,
        id: DimensionId,
        handle: DimHandle,
        budget: ThreadBudget,
    ) {
        let loads = self
            .regional
            .then(|| Loads::with_loader(handle.loader, budget));
        let mut map = self.map.write().unwrap_or_else(|e| e.into_inner());
        map.insert(id, Arc::new((handle.pubs, loads)));
    }

    pub(super) fn get(&self, id: &DimensionId) -> Option<Extra> {
        let map = self.map.read().unwrap_or_else(|e| e.into_inner());
        map.get(id).cloned()
    }
}
