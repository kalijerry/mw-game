//! 混合区块的调色板维护，逐格下标只在需要时升位宽与写时复制。

use super::{bits_for, Cells, Chunk, LocalPos, Mixed, Packed, Storage};
use crate::{BlockId, CHUNK_VOLUME};
use std::sync::Arc;

impl Mixed {
    /// 空气或实心块第一次写入不同值。直接填入两种数量，避免把单项向量各扩容一次。
    /// 展开只发生一次，让分配和升位宽都留在日常写格的路径外。
    #[cold]
    pub(super) fn first(i: usize, old: BlockId, id: BlockId) -> Self {
        let mut data = Packed::new(1);
        data.set(i, 1);
        Self {
            palette: vec![old, id],
            counts: vec![CHUNK_VOLUME as u32 - 1, 1],
            data: Arc::new(Cells::Packed(data)),
        }
    }

    #[inline]
    pub(super) fn set(&mut self, i: usize, id: BlockId) -> BlockId {
        // 升位宽不改变已有下标，旧下标读一次就够。
        let old_idx = self.data.get(i);
        let old = self.palette[old_idx];
        if old != id {
            let new_idx = self
                .palette
                .iter()
                .position(|&b| b == id)
                .unwrap_or_else(|| self.add(id));
            Cells::writable_arc(&mut self.data).set(i, new_idx);
            self.counts[old_idx] -= 1;
            self.counts[new_idx] += 1;
        }
        old
    }

    /// 加入新调色板项，必要时升位宽。
    #[cold]
    fn add(&mut self, id: BlockId) -> usize {
        self.palette.push(id);
        self.counts.push(0);
        let need = bits_for(self.palette.len());
        if self.data.bits() < need {
            let mut bigger = Packed::new(need);
            (0..CHUNK_VOLUME).for_each(|i| bigger.set(i, self.data.get(i)));
            self.data = Arc::new(Cells::Packed(bigger));
        }
        self.palette.len() - 1
    }
}

impl Chunk {
    /// 删去已无方块的调色板项，能收缩时降位宽或回到单一方块。
    pub fn compact(&mut self) {
        let Storage::Mixed(m) = &mut self.storage else {
            return;
        };
        if !m.counts.contains(&0) {
            return;
        }
        // 唯一保留下来的项不一定是第 0 项。直接替换，不建临时表，不触碰修订号。
        if let Some(i) = m.counts.iter().position(|&c| c == CHUNK_VOLUME as u32) {
            self.storage = Storage::Uniform(m.palette[i]);
            return;
        }
        let mut remap = vec![0usize; m.palette.len()];
        let live = m.counts.iter().filter(|&&c| c > 0).count();
        let mut palette = Vec::with_capacity(live);
        let mut counts = Vec::with_capacity(live);
        for (i, &n) in m.counts.iter().enumerate() {
            if n > 0 {
                remap[i] = palette.len();
                palette.push(m.palette[i]);
                counts.push(n);
            }
        }
        let mut data = Packed::new(bits_for(palette.len()));
        (0..CHUNK_VOLUME).for_each(|i| data.set(i, remap[m.data.get(i)]));
        m.data = Arc::new(Cells::Packed(data));
        m.palette = palette;
        m.counts = counts;
    }

    /// 把区块里的方块编号逐个换成 `f(旧编号)`，只改调色板，不触碰逐格数据（`f` 把两个编号并成一个时才重建）。
    /// 读档时用来把存档编号换成当前注册表的编号。
    pub fn remap_blocks(&mut self, f: impl Fn(BlockId) -> BlockId) {
        let m = match &mut self.storage {
            Storage::Uniform(id) => {
                *id = f(*id);
                return;
            }
            Storage::Mixed(m) => m,
        };
        let new: Vec<BlockId> = m.palette.iter().map(|&b| f(b)).collect();
        let mut seen = std::collections::HashSet::new();
        if new.iter().all(|b| seen.insert(*b)) {
            m.palette = new;
            return;
        }
        let cells: Vec<BlockId> = (0..CHUNK_VOLUME).map(|i| new[m.data.get(i)]).collect();
        *self = Chunk::filled(cells[0]);
        for (i, id) in cells.into_iter().enumerate() {
            self.set(LocalPos::from_index(i), id);
        }
        self.compact();
    }
}
