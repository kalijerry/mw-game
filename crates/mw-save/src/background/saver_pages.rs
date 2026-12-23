//! [`Saver`] 的不可变脏页暂存、四类字节预算查询与固定代读者接口。

use super::limits::BudgetBreakdown;
use super::pages::PageSnapshot;
use super::pinned::PinnedReader;
use super::saver::Saver;
use crate::error::SaveError;
use crate::generation::{SaveIo, MAIN_DIM};
use crate::paged::{validate_domain, MAX_PAGE_BYTES};
use std::sync::Arc;

impl<Io: SaveIo + Send + 'static> Saver<Io> {
    /// 暂存一个主维度不可变脏页（在后台写盘线程编码，主线程不调用 `encode`）。
    /// 若单页估算字节或临时内存超过硬上限，立即报错以免永久等待。
    pub fn stage_dirty_page(
        &mut self,
        domain: &str,
        key: u64,
        rev: u64,
        snapshot: Arc<dyn PageSnapshot>,
    ) -> Result<u64, SaveError> {
        self.stage_dim_dirty_page(MAIN_DIM, domain, key, rev, snapshot)
    }

    /// 暂存指定维度（`FileSlug`）的一个不可变脏页。
    pub fn stage_dim_dirty_page(
        &mut self,
        dim: &str,
        domain: &str,
        key: u64,
        rev: u64,
        snapshot: Arc<dyn PageSnapshot>,
    ) -> Result<u64, SaveError> {
        validate_domain(domain)?;
        let frozen = snapshot.approx_bytes();
        let temp = snapshot.temp_bytes();
        if frozen > MAX_PAGE_BYTES {
            return Err(SaveError::Corrupt(format!(
                "分页域：{domain} 第 {key} 页估算大小超过单页上限"
            )));
        }
        if frozen.saturating_add(temp) > self.limits.hard_bytes {
            return Err(SaveError::Corrupt(format!(
                "分页域：{domain} 第 {key} 页超过硬字节预算"
            )));
        }
        Ok(self.pages.stage_dirty(dim, domain, key, rev, snapshot))
    }

    /// 暂存删除主维度分页域里的一个页（携带单调序号）。
    pub fn stage_remove_page(&mut self, domain: &str, key: u64) -> u64 {
        self.stage_dim_remove_page(MAIN_DIM, domain, key)
    }

    /// 暂存删除指定维度分页域里的一个页（携带单调序号）。
    pub fn stage_dim_remove_page(&mut self, dim: &str, domain: &str, key: u64) -> u64 {
        self.pages.stage_remove(dim, domain, key)
    }

    /// 暂存主维度分页域的目录根字节（携带单调序号）。
    pub fn stage_page_root(&mut self, domain: &str, root: Arc<[u8]>) -> u64 {
        self.stage_dim_page_root(MAIN_DIM, domain, root)
    }

    /// 暂存指定维度分页域的目录根字节（携带单调序号）。
    pub fn stage_dim_page_root(&mut self, dim: &str, domain: &str, root: Arc<[u8]>) -> u64 {
        self.pages.stage_root(dim, domain, root)
    }

    /// 返回当前四类字节预算明细：冻结页、待写、在途和编码临时内存。
    pub fn budget(&self) -> BudgetBreakdown {
        let domain_bytes = self
            .domains
            .values()
            .fold(0usize, |acc, (_, b)| acc.saturating_add(b.len()));
        let meta_bytes = self.meta.as_ref().map_or(0, |(_, b)| b.len());
        let pending_writes = self
            .pending
            .bytes()
            .saturating_add(domain_bytes)
            .saturating_add(meta_bytes)
            .saturating_add(self.dims.approx_bytes())
            .saturating_add(self.pages.root_bytes());
        let in_flight = self
            .in_flight_bytes
            .values()
            .fold(0usize, |acc, &b| acc.saturating_add(b));
        let temp_encoding = self
            .pages
            .temp_bytes()
            .saturating_add(self.writer.temp_budget().current());
        BudgetBreakdown {
            frozen_pages: self.pages.frozen_bytes(),
            pending_writes,
            in_flight,
            temp_encoding,
            peak_temp_encoding: self.writer.temp_budget().peak(),
        }
    }

    /// 固定当前已提交一代并返回只读句柄；在句柄释放前回收不会删掉该代引用的任何文件。
    pub fn pin_current(&self, io: Box<dyn SaveIo + Send + Sync>) -> Option<PinnedReader> {
        let manifest = self.latest_manifest()?;
        let pin = self.writer.pin_table().pin((*manifest).clone());
        Some(PinnedReader::new(pin, manifest, io))
    }

    /// 待提交内容超过软上限：调用方应提前触发一次 [`Saver::kick`]。
    pub fn needs_early_kick(&self) -> bool {
        self.pending.len() >= self.limits.soft_chunks
            || self.budget().total() >= self.limits.soft_bytes
    }

    /// 超过硬上限且后台通道仍满载：应暂停卸载脏区块（留在内存、降低流式加载速率）。
    pub fn pause_evictions(&self) -> bool {
        self.outstanding >= 2
            && (self.pending.len() >= self.limits.hard_chunks
                || self.budget().total() >= self.limits.hard_bytes)
    }

    /// 连续失败次数。
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// 连续失败达到 [`super::saver::FAIL_WARN`]，界面应提示“磁盘写入失败”。
    pub fn failing(&self) -> bool {
        self.failures >= super::saver::FAIL_WARN
    }

    /// 最近一次写盘失败的原因。
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// 在途批次数。
    pub fn outstanding(&self) -> usize {
        self.outstanding
    }
}
