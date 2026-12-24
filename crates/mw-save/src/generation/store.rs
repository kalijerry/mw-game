//! 代文件存档的只读侧：找出最新的完整一代，按清单读取文件，清理孤儿。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names::{self, is_main, Pos3, MAIN_DIM};
use super::pins::PinTable;
use super::scan::Scan;
use crate::error::SaveError;
use std::collections::BTreeSet;

/// 代文件存档。读档只认完整写完的一代；写入走 [`super::CommitTx`]。
pub struct GenStore<Io: SaveIo> {
    pub(super) io: Io,
    pub(super) cur: Option<Manifest>,
    pub(super) prev: Option<Manifest>,
    pub(super) pinned: Vec<Manifest>,
    pub(super) reader_pins: PinTable,
    pub(super) next_gen: u64,
    pub(super) problems: Vec<String>,
    fell_back: bool,
}

pub(super) fn verify(io: &dyn SaveIo, f: &FileRef, full: bool) -> Result<Vec<u8>, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("{}：{what}", f.name));
    if io.len(&f.name)? != Some(f.len) {
        return Err(bad("缺失或字节数不符"));
    }
    if !full {
        return Ok(Vec::new());
    }
    let bytes = io.read(&f.name)?;
    if !f.matches_sum(&bytes) {
        return Err(bad("校验不符"));
    }
    Ok(bytes)
}

impl<Io: SaveIo> GenStore<Io> {
    /// 只读打开：不改任何文件。没有任何清单时得到空存储（第 0 代）。
    ///
    /// 读的同时另一线程可能正在提交并回收旧代：出了问题而清单列表已经变了，就重新扫。
    pub fn open(io: Io) -> Result<Self, SaveError> {
        let Scan {
            next_gen,
            found,
            problems,
            fell_back,
        } = super::scan::settled(&io)?;
        let mut it = found.into_iter();
        Ok(Self {
            io,
            cur: it.next(),
            prev: it.next(),
            pinned: Vec::new(),
            reader_pins: PinTable::new(),
            next_gen,
            problems,
            fell_back,
        })
    }

    /// 最新的清单没通过校验，当前拿到的是更早的一代。
    pub fn fell_back(&self) -> bool {
        self.fell_back
    }

    /// 以同一份已校验的当前代视图，在另一个 I/O 上开一个存储（后台写盘线程用，不重新校验）。
    /// 巡检钉住状态不继承；读者固定代表与本存储共享；新存储从同一个下一代号继续。
    pub fn view_clone<Io2: SaveIo>(&self, io: Io2) -> GenStore<Io2> {
        GenStore {
            io,
            cur: self.cur.clone(),
            prev: self.prev.clone(),
            pinned: Vec::new(),
            reader_pins: self.reader_pins.clone(),
            next_gen: self.next_gen,
            problems: Vec::new(),
            fell_back: self.fell_back,
        }
    }

    /// 当前代号，空存储为 0。
    pub fn generation(&self) -> u64 {
        self.cur.as_ref().map_or(0, |m| m.gen)
    }

    pub(crate) fn next_generation(&self) -> u64 {
        self.next_gen
    }

    /// 当前代清单。
    pub fn manifest(&self) -> Option<&Manifest> {
        self.cur.as_ref()
    }

    /// 读档时遇到的问题（跳过的不完整代等）。
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// 取回底层 I/O（测试用）。
    pub fn into_io(self) -> Io {
        self.io
    }

    /// 读当前代的元数据文件。
    pub fn read_meta(&self) -> Result<Option<Vec<u8>>, SaveError> {
        self.cur
            .as_ref()
            .map(|m| verify(&self.io, &m.meta, true))
            .transpose()
    }

    /// 读主维度的一个状态域。没有这个域返回 `None`。
    pub fn read_domain(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        self.read_domain_in(MAIN_DIM, domain)
    }

    /// 读指定维度的一个状态域。
    pub fn read_domain_in(&self, dim: &str, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let m = self.cur.as_ref();
        let f = if is_main(dim) {
            m.and_then(|m| m.domains.get(domain))
        } else {
            m.and_then(|m| m.dim_domains.get(&(dim.to_string(), domain.to_string())))
        };
        f.map(|f| verify(&self.io, f, true)).transpose()
    }

    /// 读主维度的一个区域文件并核对校验和。没有这个区域返回 `None`。
    pub fn read_region(&self, pos: Pos3) -> Result<Option<Vec<u8>>, SaveError> {
        self.read_region_in(MAIN_DIM, pos)
    }

    /// 读指定维度的一个区域文件并核对校验和。
    pub fn read_region_in(&self, dim: &str, pos: Pos3) -> Result<Option<Vec<u8>>, SaveError> {
        let m = self.cur.as_ref();
        let f = if is_main(dim) {
            m.and_then(|m| m.regions.get(&pos))
        } else {
            m.and_then(|m| m.dim_regions.get(&(dim.to_string(), pos)))
        };
        f.map(|f| verify(&self.io, f, true)).transpose()
    }

    /// 钉住当前 `prev` 代清单（开档后台区域校验完成前阻止 GC 回收开档时的 `N-1`）。
    pub fn pin_prev(&mut self) -> Option<u64> {
        self.pinned = self.prev.iter().cloned().collect();
        self.pinned_generation()
    }

    /// 钉住开档时的 `N-1` 与当前 `N` 两代清单。后台巡检校验的是第 `N` 代，
    /// 巡检期间连续提交会让 `N` 滑出保留窗口，必须一起钉住才不会被回收。
    /// 返回被钉住的最旧一代代号。
    pub fn pin_open(&mut self) -> Option<u64> {
        self.pinned = self.prev.iter().chain(self.cur.iter()).cloned().collect();
        self.pinned_generation()
    }

    /// 解除钉住的旧代清单，恢复正常两代回收。
    pub fn unpin(&mut self) {
        self.pinned.clear();
    }

    /// 当前被钉住的最旧一代代号；未钉住返回 `None`。
    pub fn pinned_generation(&self) -> Option<u64> {
        self.pinned
            .iter()
            .map(|m| m.gen)
            .chain(self.reader_pins.oldest_gen())
            .min()
    }

    /// 共享给后台协调者与读者的固定代表句柄。
    pub fn pin_table(&self) -> PinTable {
        self.reader_pins.clone()
    }

    /// 返回当前代全部区域文件引用（含主维度、额外维度与全部增量补丁）。
    pub fn region_refs(&self) -> Vec<FileRef> {
        self.cur
            .as_ref()
            .map(|m| {
                m.regions
                    .values()
                    .chain(m.region_deltas.values().flatten())
                    .chain(m.dim_regions.values())
                    .chain(m.dim_region_deltas.values().flatten())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 清理崩溃遗留的临时文件和不被保留两代引用的受管文件，返回删除个数。
    /// 只碰白名单文件名；调用方必须持有存档锁（只读打开的场合不要调用）。
    pub fn cleanup_orphans(&mut self) -> Result<usize, SaveError> {
        let keep = self.kept_names();
        let mut dead = self.io.list()?;
        dead.retain(|n| names::is_managed(n) && !keep.contains(n));
        // 先删清单：中途被读到或崩溃时，不会留下清单在、文件没了的一代。
        dead.sort_by_key(|n| names::parse_manifest(n).is_none());
        for name in &dead {
            self.io.remove(name)?;
        }
        Ok(dead.len())
    }

    pub(super) fn kept_names(&self) -> BTreeSet<String> {
        let mut keep = BTreeSet::new();
        let reader_manifests = self.reader_pins.manifests();
        for m in self
            .cur
            .iter()
            .chain(self.prev.iter())
            .chain(self.pinned.iter())
            .chain(reader_manifests.iter())
        {
            keep.insert(names::manifest_name(m.gen));
            keep.extend(m.files().map(String::from));
        }
        keep
    }
}
