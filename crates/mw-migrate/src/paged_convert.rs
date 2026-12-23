//! 整域与分页域在独立副本上的双向转换与核对（#1239）。
//!
//! 始终只读打开源存档并在新目录写入转换后的副本，绝不原地修改源存档；
//! 转换完成后会重新只读打开目标目录，核对逻辑字节（状态、预约、回执）逐字节一致，
//! 以及其他域、停用域、地形区域与额外维度原样保留。

use crate::paged_convert_io::{check_dirs, populate_copy, write_stub, CopyStore};
use crate::MigrateError;
use mw_save::generation::{DirIo, GenStore};
use mw_save::paged::{
    is_page_directory, page_domain_name, read_paged_with, write_paged, PageLedger,
};
use mw_save::SaveError;
use std::collections::BTreeMap;
use std::path::Path;

/// 单页解码记录：`(页键, 页修订, 页载荷)`。
pub type PageRecord = (u64, u64, Vec<u8>);

/// 拆分后的分页内容：`(目录根字节, 页列表)`。
pub type SplitPages = (Vec<u8>, Vec<PageRecord>);

/// 整域拆分为分页内容的回调函数类型。
pub type SplitFn = dyn Fn(&[u8]) -> Result<SplitPages, String>;

/// 分页内容拼回整域字节的回调函数类型。
pub type JoinFn = dyn Fn(&[u8], &[PageRecord]) -> Result<Vec<u8>, String>;

/// 一次整域与分页域互转的描述。`mw-migrate` 不认识业务格式，由调用方提供无损拆分与拼回函数。
pub struct PagedConvertSpec<'a> {
    /// 目标维度 `FileSlug`（主维度传 [`mw_save::generation::MAIN_DIM`]）。
    pub dim: &'a str,
    /// 目标逻辑状态域名。
    pub domain: &'a str,
    /// 整域字节拆分成 `(根字节, [(页键, 页修订, 页载荷)])`。
    pub split: &'a SplitFn,
    /// `(根字节, &[(页键, 页修订, 页载荷)])` 拼回整域字节。
    pub join: &'a JoinFn,
}

/// 转换与回读核对结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagedConvertReport {
    /// 源代号。
    pub source_generation: u64,
    /// 目标代号。
    pub target_generation: u64,
    /// 目标布局里该域的页数（反向导出为整域时为 0）。
    pub pages: usize,
    /// 整域逻辑字节数。
    pub whole_bytes: usize,
    /// 原样保留的其他状态域数（含主维度与额外维度的停用域）。
    pub preserved_domains: usize,
    /// 原样保留的地形区域与增量补丁数。
    pub preserved_regions: usize,
}

/// 在新副本 `dst_dir` 上把 `src_dir` 中的整域 `(dim, domain)` 转为分页布局，并回读核对一致。
///
/// 若目标域已是分页布局、格式版本过新、或单页超限，直接报错且不修改源目录。
pub fn convert_whole_to_paged(
    src_dir: &Path,
    dst_dir: &Path,
    spec: &PagedConvertSpec<'_>,
) -> Result<PagedConvertReport, MigrateError> {
    check_dirs(src_dir, dst_dir)?;
    let src = GenStore::open(DirIo::open_readonly(src_dir)?)?;
    let source_generation = src.generation();
    let whole = src
        .read_domain_in(spec.dim, spec.domain)?
        .ok_or_else(|| SaveError::Corrupt(format!("源存档缺少域 {}", spec.domain)))?;
    if is_page_directory(&whole) {
        return Err(MigrateError::Save(SaveError::Corrupt(format!(
            "域 {} 已是分页布局",
            spec.domain
        ))));
    }
    let (root, mut pages) = (spec.split)(&whole).map_err(SaveError::Corrupt)?;
    let mut payloads: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
    let mut revs = Vec::with_capacity(pages.len());
    for (key, rev, bytes) in pages.drain(..) {
        if payloads.insert(key, bytes).is_some() {
            return Err(MigrateError::Save(SaveError::Corrupt(format!(
                "拆分结果存在重复页键 {key}"
            ))));
        }
        revs.push((key, rev));
    }
    let mut staging = CopyStore {
        data: BTreeMap::new(),
    };
    let mut ledger = PageLedger::default();
    write_paged(
        &mut staging,
        spec.domain,
        &root,
        &revs,
        &mut ledger,
        &mut |key| payloads.remove(&key).unwrap_or_default(),
    )?;
    let page_count = revs.len();
    let extra_puts: Vec<(String, String, Vec<u8>)> = staging
        .data
        .into_iter()
        .map(|(k, v)| (spec.dim.to_string(), k, v))
        .collect();
    let mut dst = GenStore::open(DirIo::new(dst_dir)?)?;
    let (target_generation, preserved_domains, preserved_regions, has_dims) = populate_copy(
        src_dir,
        &src,
        &mut dst,
        spec.dim,
        spec.domain,
        true,
        extra_puts,
    )?;
    write_stub(dst_dir, has_dims)?;

    // 独立回读核对整域逻辑字节完全一致。
    let check = GenStore::open(DirIo::open_readonly(dst_dir)?)?;
    let dir_bytes = check
        .read_domain_in(spec.dim, spec.domain)?
        .ok_or_else(|| SaveError::Corrupt("回读缺失分页目录".into()))?;
    let read_back = read_paged_with(
        &mut |name| check.read_domain_in(spec.dim, name),
        spec.domain,
        &dir_bytes,
    )?;
    let joined = (spec.join)(&read_back.root, &read_back.pages).map_err(SaveError::Corrupt)?;
    if joined != whole {
        return Err(MigrateError::BadOutput);
    }
    for &(key, _) in &revs {
        let pname = page_domain_name(spec.domain, key);
        if check.read_domain_in(spec.dim, &pname)?.is_none() {
            return Err(MigrateError::BadOutput);
        }
    }
    Ok(PagedConvertReport {
        source_generation,
        target_generation,
        pages: page_count,
        whole_bytes: whole.len(),
        preserved_domains,
        preserved_regions,
    })
}

/// 在新副本 `dst_dir` 上把 `src_dir` 中的分页域 `(dim, domain)` 反向导出为整域并移除页文件。
///
/// 遇到未来格式版本目录时直接返回 [`MigrateError::Save`] 内的 [`SaveError::Version`]。
pub fn export_paged_to_whole(
    src_dir: &Path,
    dst_dir: &Path,
    spec: &PagedConvertSpec<'_>,
) -> Result<PagedConvertReport, MigrateError> {
    check_dirs(src_dir, dst_dir)?;
    let src = GenStore::open(DirIo::open_readonly(src_dir)?)?;
    let source_generation = src.generation();
    let dir_bytes = src
        .read_domain_in(spec.dim, spec.domain)?
        .ok_or_else(|| SaveError::Corrupt(format!("源存档缺少域 {}", spec.domain)))?;
    if !is_page_directory(&dir_bytes) {
        return Err(MigrateError::Save(SaveError::Corrupt(format!(
            "域 {} 不是分页布局",
            spec.domain
        ))));
    }
    let paged = read_paged_with(
        &mut |name| src.read_domain_in(spec.dim, name),
        spec.domain,
        &dir_bytes,
    )?;
    let whole = (spec.join)(&paged.root, &paged.pages).map_err(SaveError::Corrupt)?;
    let extra_puts = vec![(spec.dim.to_string(), spec.domain.to_string(), whole.clone())];
    let mut dst = GenStore::open(DirIo::new(dst_dir)?)?;
    let (target_generation, preserved_domains, preserved_regions, has_dims) = populate_copy(
        src_dir,
        &src,
        &mut dst,
        spec.dim,
        spec.domain,
        true,
        extra_puts,
    )?;
    write_stub(dst_dir, has_dims)?;

    let check = GenStore::open(DirIo::open_readonly(dst_dir)?)?;
    let got = check
        .read_domain_in(spec.dim, spec.domain)?
        .ok_or_else(|| SaveError::Corrupt("回读缺失导出整域".into()))?;
    if got != whole {
        return Err(MigrateError::BadOutput);
    }
    Ok(PagedConvertReport {
        source_generation,
        target_generation,
        pages: 0,
        whole_bytes: whole.len(),
        preserved_domains,
        preserved_regions,
    })
}
