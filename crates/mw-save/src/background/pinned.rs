//! 固定代只读读者：持有引用计数 [`PinHandle`]，读固定一代的元数据、状态域、分页域与区域。
//!
//! 即使前台持续提交新代并触发回收，固定代清单及其引用的所有数据文件在 [`PinnedReader`]
//! 释放前都保证不会被删除。

use crate::error::SaveError;
use crate::generation::{FileRef, Manifest, PinHandle, SaveIo, MAIN_DIM};
use crate::paged::{read_paged_with, PagedDomain};
use crate::region::{self, Entries};
use mw_coord::Coord;
use std::sync::Arc;

/// 固定在某个已提交一代上的只读视图。
pub struct PinnedReader {
    _pin: PinHandle,
    manifest: Arc<Manifest>,
    io: Box<dyn SaveIo + Send + Sync>,
}

impl PinnedReader {
    pub(super) fn new(
        pin: PinHandle,
        manifest: Arc<Manifest>,
        io: Box<dyn SaveIo + Send + Sync>,
    ) -> Self {
        Self {
            _pin: pin,
            manifest,
            io,
        }
    }

    /// 固定的代号。
    pub fn generation(&self) -> u64 {
        self.manifest.gen
    }

    /// 固定的清单快照。
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn read_ref(&self, f: &FileRef) -> Result<Vec<u8>, SaveError> {
        let bytes = self.io.read(&f.name)?;
        if !f.matches(&bytes) {
            return Err(SaveError::Corrupt(format!("{}：校验不符", f.name)));
        }
        Ok(bytes)
    }

    /// 读固定代的元数据。
    pub fn read_meta(&self) -> Result<Vec<u8>, SaveError> {
        self.read_ref(&self.manifest.meta)
    }

    /// 读固定代主维度的一个状态域。
    pub fn read_domain(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        self.read_domain_in(MAIN_DIM, domain)
    }

    /// 读固定代指定维度的一个状态域。
    pub fn read_domain_in(&self, dim: &str, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let f = if dim == MAIN_DIM {
            self.manifest.domains.get(domain)
        } else {
            self.manifest
                .dim_domains
                .get(&(dim.to_string(), domain.to_string()))
        };
        f.map(|f| self.read_ref(f)).transpose()
    }

    /// 读固定代主维度的一个分页域（目录与全部页）。
    pub fn read_paged_domain(&self, domain: &str) -> Result<Option<PagedDomain>, SaveError> {
        self.read_paged_domain_in(MAIN_DIM, domain)
    }

    /// 读固定代指定维度的一个分页域（目录与全部页）。
    pub fn read_paged_domain_in(
        &self,
        dim: &str,
        domain: &str,
    ) -> Result<Option<PagedDomain>, SaveError> {
        let Some(dir_bytes) = self.read_domain_in(dim, domain)? else {
            return Ok(None);
        };
        read_paged_with(
            &mut |name| self.read_domain_in(dim, name),
            domain,
            &dir_bytes,
        )
        .map(Some)
    }

    /// 读固定代主维度的一个区域合并条目。
    pub fn read_region_entries(&self, r: [Coord; 3]) -> Result<Option<Entries>, SaveError> {
        self.read_region_entries_in(MAIN_DIM, r)
    }

    /// 读固定代指定维度的一个区域合并条目。
    pub fn read_region_entries_in(
        &self,
        dim: &str,
        r: [Coord; 3],
    ) -> Result<Option<Entries>, SaveError> {
        let (base, deltas) = if dim == MAIN_DIM {
            (
                self.manifest.regions.get(&r),
                self.manifest.region_deltas.get(&r),
            )
        } else {
            let key = (dim.to_string(), r);
            (
                self.manifest.dim_regions.get(&key),
                self.manifest.dim_region_deltas.get(&key),
            )
        };
        let Some(base) = base else {
            return Ok(None);
        };
        let base_bytes = self.read_ref(base)?;
        let mut delta_bufs = Vec::new();
        if let Some(ds) = deltas {
            for d in ds {
                delta_bufs.push(self.read_ref(d)?);
            }
        }
        let refs: Vec<&[u8]> = delta_bufs.iter().map(Vec::as_slice).collect();
        region::decode_chain(Some(&base_bytes), &refs).map(Some)
    }
}
