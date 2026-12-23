//! 不可变脏页的后台编码与单调序号暂存。
//!
//! 持有者只交出实现了 [`PageSnapshot`] 的不可变页快照，不在主线程编码整域或脏页；
//! 写盘线程仅对脏页执行 [`PageSnapshot::encode`]，校验单页上限与目录版本后，
//! 与目录更新、删空页、跨页移动及地形区块在同一代事务内提交。

use std::collections::BTreeMap;
use std::sync::Arc;

/// 持有者交给写盘线程的不可变脏页快照。
pub trait PageSnapshot: Send + Sync {
    /// 冻结页自身占用的估算字节（计入字节预算）。
    fn approx_bytes(&self) -> usize;
    /// 后台编码该页时预计需要的临时缓冲字节（默认与冻结字节相同）。
    fn temp_bytes(&self) -> usize {
        self.approx_bytes()
    }
    /// 纯编码函数：只在写盘线程调用，不得修改外部共享状态。
    fn encode(&self) -> Vec<u8>;
}

/// 一次提交里的单页写入项。
#[derive(Clone)]
pub struct DirtyPageItem {
    /// 维度 `FileSlug`（主维度为 [`crate::generation::MAIN_DIM`]）。
    pub dim: String,
    /// 逻辑状态域名。
    pub domain: String,
    /// 稳定页键。
    pub key: u64,
    /// 持有者给出的单调页修订。
    pub rev: u64,
    /// 暂存时的全局单调序号。
    pub seq: u64,
    /// 冻结快照估算字节。
    pub frozen_bytes: usize,
    /// 编码临时内存估算字节。
    pub temp_bytes: usize,
    /// 不可变页快照。
    pub snapshot: Arc<dyn PageSnapshot>,
}

/// 一次提交里的单页删除项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedPageItem {
    /// 维度 `FileSlug`。
    pub dim: String,
    /// 逻辑状态域名。
    pub domain: String,
    /// 被删页键。
    pub key: u64,
    /// 暂存时的全局单调序号。
    pub seq: u64,
}

/// 一次提交里的目录根数据更新项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRootItem {
    /// 维度 `FileSlug`。
    pub dim: String,
    /// 逻辑状态域名。
    pub domain: String,
    /// 暂存时的全局单调序号。
    pub seq: u64,
    /// 根字节。
    pub root: Arc<[u8]>,
}

/// 交给写盘线程的分页批次。
#[derive(Clone, Default)]
pub struct PagedBatch {
    /// 待编码并写出的脏页。
    pub dirty: Vec<DirtyPageItem>,
    /// 待删除的空页或移除页。
    pub removed: Vec<RemovedPageItem>,
    /// 待更新的目录根数据。
    pub roots: Vec<PageRootItem>,
}

impl PagedBatch {
    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.dirty.is_empty() && self.removed.is_empty() && self.roots.is_empty()
    }

    pub(super) fn frozen_bytes(&self) -> usize {
        self.dirty
            .iter()
            .fold(0usize, |acc, d| acc.saturating_add(d.frozen_bytes))
            .saturating_add(
                self.roots
                    .iter()
                    .fold(0usize, |acc, r| acc.saturating_add(r.root.len())),
            )
    }

    pub(super) fn temp_bytes(&self) -> usize {
        self.dirty
            .iter()
            .fold(0usize, |acc, d| acc.saturating_add(d.temp_bytes))
    }

    pub(super) fn ack(&self) -> PageAck {
        PageAck {
            dirty: self
                .dirty
                .iter()
                .map(|d| (d.dim.clone(), d.domain.clone(), d.key, d.seq))
                .collect(),
            removed: self
                .removed
                .iter()
                .map(|r| (r.dim.clone(), r.domain.clone(), r.key, r.seq))
                .collect(),
            roots: self
                .roots
                .iter()
                .map(|r| (r.dim.clone(), r.domain.clone(), r.seq))
                .collect(),
        }
    }
}

/// 分页批次提交后的回执；只清序号仍相符的暂存项。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageAck {
    /// 已落盘写入的 `(维度, 域名, 页键, 序号)`。
    pub dirty: Vec<(String, String, u64, u64)>,
    /// 已落盘删除的 `(维度, 域名, 页键, 序号)`。
    pub removed: Vec<(String, String, u64, u64)>,
    /// 已落盘更新根数据的 `(维度, 域名, 序号)`。
    pub roots: Vec<(String, String, u64)>,
}

type PageKey = (String, String, u64);
type DomKey = (String, String);

/// 主线程侧的分页暂存表，写入与删除共用同一个单调序号。
#[derive(Default)]
pub(super) struct PageStage {
    dirty: BTreeMap<PageKey, DirtyPageItem>,
    removed: BTreeMap<PageKey, u64>,
    roots: BTreeMap<DomKey, (u64, Arc<[u8]>)>,
    seq: u64,
}

impl PageStage {
    pub(super) fn is_empty(&self) -> bool {
        self.dirty.is_empty() && self.removed.is_empty() && self.roots.is_empty()
    }

    pub(super) fn stage_dirty(
        &mut self,
        dim: &str,
        domain: &str,
        key: u64,
        rev: u64,
        snapshot: Arc<dyn PageSnapshot>,
    ) -> u64 {
        self.seq += 1;
        let pk = (dim.to_string(), domain.to_string(), key);
        self.removed.remove(&pk);
        let frozen_bytes = snapshot.approx_bytes();
        let temp_bytes = snapshot.temp_bytes();
        self.dirty.insert(
            pk,
            DirtyPageItem {
                dim: dim.to_string(),
                domain: domain.to_string(),
                key,
                rev,
                seq: self.seq,
                frozen_bytes,
                temp_bytes,
                snapshot,
            },
        );
        self.seq
    }

    pub(super) fn stage_remove(&mut self, dim: &str, domain: &str, key: u64) -> u64 {
        self.seq += 1;
        let pk = (dim.to_string(), domain.to_string(), key);
        self.dirty.remove(&pk);
        self.removed.insert(pk, self.seq);
        self.seq
    }

    pub(super) fn stage_root(&mut self, dim: &str, domain: &str, root: Arc<[u8]>) -> u64 {
        self.seq += 1;
        self.roots
            .insert((dim.to_string(), domain.to_string()), (self.seq, root));
        self.seq
    }

    pub(super) fn frozen_bytes(&self) -> usize {
        self.dirty
            .values()
            .fold(0usize, |acc, d| acc.saturating_add(d.frozen_bytes))
    }

    pub(super) fn root_bytes(&self) -> usize {
        self.roots
            .values()
            .fold(0usize, |acc, (_, r)| acc.saturating_add(r.len()))
    }

    pub(super) fn temp_bytes(&self) -> usize {
        self.dirty
            .values()
            .fold(0usize, |acc, d| acc.saturating_add(d.temp_bytes))
    }

    pub(super) fn build(&self) -> PagedBatch {
        PagedBatch {
            dirty: self.dirty.values().cloned().collect(),
            removed: self
                .removed
                .iter()
                .map(|((dim, domain, key), seq)| RemovedPageItem {
                    dim: dim.clone(),
                    domain: domain.clone(),
                    key: *key,
                    seq: *seq,
                })
                .collect(),
            roots: self
                .roots
                .iter()
                .map(|((dim, domain), (seq, root))| PageRootItem {
                    dim: dim.clone(),
                    domain: domain.clone(),
                    seq: *seq,
                    root: Arc::clone(root),
                })
                .collect(),
        }
    }

    pub(super) fn ack(&mut self, ack: &PageAck) {
        for (dim, domain, key, seq) in &ack.dirty {
            let pk = (dim.clone(), domain.clone(), *key);
            if self.dirty.get(&pk).is_some_and(|cur| cur.seq == *seq) {
                self.dirty.remove(&pk);
            }
        }
        for (dim, domain, key, seq) in &ack.removed {
            let pk = (dim.clone(), domain.clone(), *key);
            if self.removed.get(&pk) == Some(seq) {
                self.removed.remove(&pk);
            }
        }
        for (dim, domain, seq) in &ack.roots {
            let dk = (dim.clone(), domain.clone());
            if self.roots.get(&dk).is_some_and(|(cur, _)| cur == seq) {
                self.roots.remove(&dk);
            }
        }
    }
}
