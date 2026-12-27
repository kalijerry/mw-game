//! 区块存储：调色板加定宽位压缩。单值区块只存一个方块编号。
//! 近期没有写入的区块可以收拢（[`Chunk::condense`]）：相同的行只存一份，读法不变，写入时自动展开。
pub mod archive;
mod build;
mod cells;
mod mixed;

use cells::{Cells, Packed};
use std::sync::Arc;

use crate::block::{BlockId, AIR};
use crate::coords::{LocalPos, CHUNK_VOLUME};

/// 一个 16³ 区块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    storage: Storage,
    revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Storage {
    Uniform(BlockId),
    Mixed(Mixed),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mixed {
    /// 调色板，下标 0 起为出现过的方块。
    palette: Vec<BlockId>,
    /// 各调色板项当前的方块数。
    counts: Vec<u32>,
    /// 逐格下标随克隆共享，写入时按需复制。
    data: Arc<Cells>,
}

impl Default for Chunk {
    fn default() -> Self {
        Self::filled(AIR)
    }
}

fn bits_for(entries: usize) -> u32 {
    match entries {
        0..=2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=256 => 8,
        _ => 16,
    }
}

impl Chunk {
    /// 整块填同一种方块。
    pub fn filled(id: BlockId) -> Self {
        Self {
            storage: Storage::Uniform(id),
            revision: 0,
        }
    }

    /// 从整块构建或归档读入。多项调色板可能含零计数的旧项，须保留到显式压紧时。
    fn from_parts(
        palette: Vec<BlockId>,
        counts: Vec<u32>,
        data: Option<Arc<Cells>>,
        revision: u64,
    ) -> Self {
        let storage = match data {
            Some(data) => Storage::Mixed(Mixed {
                palette,
                counts,
                data,
            }),
            None => Storage::Uniform(palette[0]),
        };
        Self { storage, revision }
    }

    /// 读取区块内局部位置 `p` 的方块编号。
    #[inline]
    pub fn get(&self, p: LocalPos) -> BlockId {
        match &self.storage {
            Storage::Uniform(id) => *id,
            Storage::Mixed(m) => m.palette[m.data.get(p.index())],
        }
    }

    /// 写入方块，返回旧值。内容未变时不增加修订号。
    pub fn set(&mut self, p: LocalPos, id: BlockId) -> BlockId {
        let old = match &mut self.storage {
            Storage::Uniform(value) => {
                let old = *value;
                if old != id {
                    self.storage = Storage::Mixed(Mixed::first(p.index(), old, id));
                }
                old
            }
            Storage::Mixed(m) => m.set(p.index(), id),
        };
        if old != id {
            self.revision += 1;
        }
        old
    }

    #[inline]
    fn data(&self) -> Option<&Cells> {
        match &self.storage {
            Storage::Uniform(_) => None,
            Storage::Mixed(m) => Some(&m.data),
        }
    }

    /// 收拢逐格数据：相同的行只存一份，返回是否有变化。内容、修订号和读法都不变，
    /// 下次写入时自动展开。省不下空间的区块保持原样。
    pub fn condense(&mut self) -> bool {
        if let Storage::Mixed(m) = &mut self.storage {
            if let Some(c) = m.data.condensed() {
                m.data = Arc::new(c);
                return true;
            }
        }
        false
    }

    /// 逐格数据当前是否为收拢形式。
    pub fn is_condensed(&self) -> bool {
        matches!(self.data(), Some(Cells::Condensed(_)))
    }

    /// 第 `r` 行（`y * 16 + z`）各格在调色板里的位置，按 x 升序。
    pub(crate) fn palette_row(&self, r: usize) -> [u16; 16] {
        self.data().map_or([0; 16], |d| d.decode_row(r))
    }

    /// 第 `r` 行有没有方块在调色板里的位置属于 `wanted`。比解开整行快得多，适合找稀少的方块。
    pub(crate) fn row_has(&self, r: usize, wanted: &[usize]) -> bool {
        match self.data() {
            Some(d) => d.row_has(r, wanted),
            None => wanted.contains(&0),
        }
    }

    /// 按线性下标升序，对与 `now` 方块不同的每一格调用 `f(下标, 本区块的方块, now 的方块)`。
    /// 两边位宽与调色板前段一致时（只编辑过几格的常见情形）整行整行地跳过相同内容。
    pub fn differences(&self, now: &Chunk, mut f: impl FnMut(usize, BlockId, BlockId)) {
        let (before, after) = (self.palette(), now.palette());
        if before == after {
            match (self.data(), now.data()) {
                (None, None) => return,
                (Some(a), Some(b)) if std::ptr::eq(a, b) => return,
                _ => {}
            }
        }
        let same_codes = before.iter().zip(after).all(|(a, b)| a == b);
        for r in 0..CHUNK_VOLUME / 16 {
            if let (true, Some(a), Some(b)) = (same_codes, self.data(), now.data()) {
                if a.bits() == b.bits() && a.row(r) == b.row(r) {
                    continue;
                }
            }
            let (a, b) = (self.palette_row(r), now.palette_row(r));
            for x in 0..16 {
                let (old, new) = (before[a[x] as usize], after[b[x] as usize]);
                if old != new {
                    f(r * 16 + x, old, new);
                }
            }
        }
    }

    /// 调色板：区块里出现过的方块（可能含已无方块的旧项，用 [`Chunk::compact`] 清理）。
    pub fn palette(&self) -> &[BlockId] {
        match &self.storage {
            Storage::Uniform(id) => std::slice::from_ref(id),
            Storage::Mixed(m) => &m.palette,
        }
    }

    fn counts(&self) -> &[u32] {
        match &self.storage {
            Storage::Uniform(_) => &[CHUNK_VOLUME as u32],
            Storage::Mixed(m) => &m.counts,
        }
    }

    /// 区块里现有的各种方块，不含调色板里已无方块的旧项。
    pub fn present(&self) -> impl Iterator<Item = BlockId> + '_ {
        let live = self.palette().iter().zip(self.counts());
        live.filter(|(_, &n)| n > 0).map(|(&b, _)| b)
    }

    /// 同 [`Chunk::present`]，并给出各方块在调色板里的位置。
    pub(crate) fn present_indexed(&self) -> impl Iterator<Item = (usize, BlockId)> + '_ {
        let all = self.palette().iter().zip(self.counts()).enumerate();
        all.filter(|(_, (_, &n))| n > 0).map(|(i, (&b, _))| (i, b))
    }

    /// 查找指定方块，按线性下标升序返回。先查调色板，再整行跳过不含它的部分。
    pub fn locations_of(&self, id: BlockId) -> Vec<LocalPos> {
        let codes: Vec<_> = self
            .present_indexed()
            .filter_map(|(i, block)| (block == id).then_some(i))
            .collect();
        let mut out = Vec::new();
        if codes.is_empty() {
            return out;
        }
        for r in 0..CHUNK_VOLUME / 16 {
            if self.row_has(r, &codes) {
                for (x, code) in self.palette_row(r).into_iter().enumerate() {
                    if self.palette()[usize::from(code)] == id {
                        out.push(LocalPos::from_index(r * 16 + x));
                    }
                }
            }
        }
        out
    }

    /// 线性下标 `i` 的方块在调色板里的位置。整块同一方块时恒为 0。
    #[inline]
    pub fn palette_index(&self, i: usize) -> usize {
        self.data().map_or(0, |d| d.get(i))
    }

    /// 内容修订号，每次实际改动加一。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 整块是同一种方块时返回它。
    pub fn uniform(&self) -> Option<BlockId> {
        match self.storage {
            Storage::Uniform(id) => Some(id),
            Storage::Mixed(_) => None,
        }
    }

    /// 是否全为空气。
    pub fn is_empty(&self) -> bool {
        self.counts()
            .iter()
            .zip(self.palette())
            .all(|(&c, &b)| c == 0 || b == AIR)
    }

    /// 非空气方块数。
    pub fn non_air(&self) -> usize {
        self.palette()
            .iter()
            .zip(self.counts())
            .filter(|(&b, _)| b != AIR)
            .map(|(_, &c)| c as usize)
            .sum()
    }

    /// 内存占用的粗略字节数，供监控使用（共享的逐格数据按每个区块各计一份）。
    pub fn heap_bytes(&self) -> usize {
        match &self.storage {
            Storage::Uniform(_) => 0,
            Storage::Mixed(m) => m.palette.len() * 6 + m.data.heap_bytes(),
        }
    }

    /// 按线性下标顺序给出全部方块。
    pub fn iter(&self) -> impl Iterator<Item = (LocalPos, BlockId)> + '_ {
        (0..CHUNK_VOLUME).map(|i| {
            let p = LocalPos::from_index(i);
            (p, self.get(p))
        })
    }

    #[cfg(test)]
    fn shares_cells_with(&self, other: &Self) -> bool {
        match (&self.storage, &other.storage) {
            (Storage::Mixed(a), Storage::Mixed(b)) => Arc::ptr_eq(&a.data, &b.data),
            _ => false,
        }
    }
}

#[cfg(test)]
mod cow_tests;
