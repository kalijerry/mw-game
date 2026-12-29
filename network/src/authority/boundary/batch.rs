//! 权威服务安全边界的提交批次：在写盘线程编码延迟快照、写入脏区块并提交一代。

use super::Copies;
use anyhow::{anyhow, Result};
use mw_save::{ChunkStore, DirStore};
use std::sync::Arc;

/// 提交成功后交回模拟线程复用的目录存储与分页账本。
pub(in crate::authority) struct Reused {
    pub(super) store: DirStore,
    pub(super) block_pages: Option<mw_factory_host::SavedBlockPages>,
    pub(super) chest_pages: Option<mw_save::paged::PageLedger>,
}

/// 已暂存的状态域、延迟快照与脏区块拷贝，提交时不再访问模拟线程状态。
pub(in crate::authority) struct Batch {
    pub(super) store: DirStore,
    pub(super) main: Arc<Copies>,
    pub(super) dims: Vec<(String, Arc<Copies>)>,
    pub(super) deferred: Option<mw_factory_host::DeferredBlocks>,
    pub(super) deferred_chests: Option<super::super::boundary_bg::DeferredChests>,
}

impl Batch {
    /// 先编码延迟容器与工厂快照，再写脏区块并刷盘；任一步失败都不提交新一代。
    pub(in crate::authority) fn write(mut self) -> (Result<()>, Option<Reused>) {
        let mut chest_pages = None;
        if let Some(chests) = self.deferred_chests.take() {
            match chests.write(&mut self.store) {
                Ok(pages) => chest_pages = Some(pages),
                Err(e) => return (Err(e), None),
            }
        }
        let mut block_pages = None;
        if let Some(deferred) = self.deferred.take() {
            match deferred.write(&mut self.store) {
                Ok(saved) => block_pages = Some(saved),
                Err(errs) => return (Err(anyhow!("工厂状态没写成：{}", errs.join("、"))), None),
            }
        }
        for (slug, copies) in &self.dims {
            self.store.in_dimension(slug, |s| put_all(s, copies));
        }
        put_all(&mut self.store, &self.main);
        match self.store.flush() {
            Ok(()) => (
                Ok(()),
                Some(Reused {
                    store: self.store,
                    block_pages,
                    chest_pages,
                }),
            ),
            Err(e) => (Err(e.into()), None),
        }
    }
}

pub(super) fn put_all(store: &mut impl ChunkStore, copies: &Copies) {
    for (pos, chunk) in copies {
        store.put(*pos, chunk);
    }
}
