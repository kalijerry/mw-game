//! 由逐格清单一次建成区块。

use super::{bits_for, Cells, Chunk, Packed};
use crate::block::{BlockId, AIR};
use crate::coords::CHUNK_VOLUME;
use std::sync::Arc;

impl Chunk {
    /// 从空气起逐格写入同一个值。与 filled 不同，保留写入次数和旧空气项。
    pub fn from_single_cell_value(id: BlockId) -> Self {
        if id == AIR {
            return Self::default();
        }
        Self::from_parts(
            vec![AIR, id],
            vec![0, CHUNK_VOLUME as u32],
            Some(Arc::new(Cells::Packed(Packed::all_ones()))),
            CHUNK_VOLUME as u64,
        )
    }

    /// 从互异且全部使用的多项调色板和逐格字节下标构建，结果与逐格 set 一致。
    pub fn from_indexed_cells(ids: &[BlockId], slots: &[u8]) -> Result<Self, &'static str> {
        const LIMIT: usize = u8::MAX as usize + 1;
        if !(2..=LIMIT).contains(&ids.len()) || slots.len() != CHUNK_VOLUME {
            return Err("地形载荷长度不符");
        }
        // 未含空气的满表还要补第 257 项，内部下标不能继续用字节。
        let size = ids.len() + usize::from(!ids.contains(&AIR));
        let mut data = Packed::new(bits_for(size));
        let mut palette = Vec::with_capacity(size);
        palette.push(AIR);
        let mut counts = vec![0; size];
        let mut remap = [u16::MAX; LIMIT];
        for (i, &slot) in slots.iter().enumerate() {
            let slot = usize::from(slot);
            let at = &mut remap[slot];
            if *at == u16::MAX {
                let id = *ids.get(slot).ok_or("地形调色板下标越界")?;
                *at = if id == AIR {
                    0
                } else {
                    if palette.contains(&id) {
                        return Err("重复地形方块");
                    }
                    palette.push(id);
                    (palette.len() - 1) as u16
                };
            }
            counts[usize::from(*at)] += 1;
            if *at != 0 {
                data.set(i, usize::from(*at));
            }
        }
        if remap[..ids.len()].contains(&u16::MAX) {
            return Err("地形调色板含未使用的编号");
        }
        if palette.len() != size {
            return Err("重复地形方块");
        }
        let revision = (CHUNK_VOLUME as u32 - counts[0]).into();
        let data = Some(Arc::new(Cells::Packed(data)));
        Ok(Self::from_parts(palette, counts, data, revision))
    }

    /// 按线性下标给出的整块方块建一个区块，与从空区块起逐格 [`Chunk::set`] 的结果完全相同
    /// （含调色板次序与修订号），但位宽只定一次，不逐格查调色板。
    ///
    /// # Panics
    ///
    /// `cells` 的长度不是 [`CHUNK_VOLUME`] 时。
    pub fn from_cells(cells: &[BlockId]) -> Self {
        assert_eq!(cells.len(), CHUNK_VOLUME, "一个区块的格数");
        // 全空气连临时表也不用建；全石头仍须保留逐格写入留下的第 0 项空气。
        if cells.iter().all(|&b| b == AIR) {
            return Self::default();
        }
        let mut palette = vec![AIR];
        let mut counts = vec![0u32];
        // 相邻格多半相同，按连续段处理：一段只查一次调色板。
        let mut runs = Vec::new();
        for run in cells.chunk_by(|a, b| a == b) {
            let at = palette
                .iter()
                .position(|&b| b == run[0])
                .unwrap_or_else(|| {
                    palette.push(run[0]);
                    counts.push(0);
                    palette.len() - 1
                });
            counts[at] += run.len() as u32;
            runs.push((at, run.len()));
        }
        let revision = (CHUNK_VOLUME as u32 - counts[0]).into();
        let data = (palette.len() > 1).then(|| {
            let mut data = Packed::new(bits_for(palette.len()));
            let mut i = 0;
            for (at, len) in runs {
                // 新建的数据全是 0 号，空气段不用写。
                if at != 0 {
                    (i..i + len).for_each(|i| data.set(i, at));
                }
                i += len;
            }
            Arc::new(Cells::Packed(data))
        });
        Self::from_parts(palette, counts, data, revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::LocalPos;

    #[test]
    fn matches_setting_every_cell_in_order() {
        for kinds in [1usize, 2, 3, 5, 17, 300] {
            for shift in [0usize, 1] {
                for run in [1usize, 7, 64] {
                    let cells: Vec<BlockId> = (0..CHUNK_VOLUME)
                        .map(|i| BlockId(((i / run * 31) % kinds + shift) as u32))
                        .collect();
                    let mut slow = Chunk::default();
                    for (i, &id) in cells.iter().enumerate() {
                        slow.set(LocalPos::from_index(i), id);
                    }
                    assert_eq!(Chunk::from_cells(&cells), slow, "{kinds} {shift} {run}");
                }
            }
        }
    }
}
