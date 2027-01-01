//! 将区块柱写成原生区块，供旧格式导入以及城市精修覆盖。

use super::Columns;
use crate::Bounds;
use anyhow::{Context, Result};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockId, Chunk, ChunkPos, Coord, AIR, CHUNK_VOLUME};

pub(crate) fn write_column(
    store: &mut DirStore,
    cx: Coord,
    cz: Coord,
    data: &Columns,
    ids: &[BlockId],
    update: bool,
    bounds: Bounds,
) -> Result<usize> {
    let mut cells = [AIR; CHUNK_VOLUME];
    let mut bytes = 0;
    let edge = !bounds.contains(cx * 16, cz * 16) || !bounds.contains(cx * 16 + 15, cz * 16 + 15);
    for cy in 0..data.sections(update) {
        let pos = ChunkPos::new(cx, cy as Coord, cz);
        let y_start = cy * 16;
        let levels = y_start..y_start + 16;
        // 高层通常全空，地下常是一整块石头。单值区块可以直接构建。
        if let Some(slot) = data
            .uniform(y_start)
            .filter(|&slot| !edge || (cy > 4 && slot == 0))
        {
            let id = *ids.get(usize::from(slot)).context("调色板索引越界")?;
            let needed = cy <= 4 || id != AIR;
            let changed = if update {
                store
                    .get(pos)?
                    .map_or(needed, |old| old.uniform() != Some(id))
            } else {
                needed
            };
            if changed {
                store.put(pos, &Chunk::filled(id));
                bytes += 64;
            }
            continue;
        }
        let mut occupied = false;
        for (i, column) in data.pillars().enumerate() {
            let x = i as Coord % 16 + cx * 16;
            let z = i as Coord / 16 + cz * 16;
            let pad = edge && !bounds.contains(x, z);
            let layer_cells = cells.iter_mut().skip(i).step_by(256);
            for (y, (&slot, cell)) in column[levels.clone()].iter().zip(layer_cells).enumerate() {
                let mut id = *ids.get(usize::from(slot)).context("调色板索引越界")?;
                // 边缘不足一个区块的部分接回平坦预设。
                if pad {
                    id = match cy * 16 + y {
                        0 => ids[1],
                        1..=60 => ids[2],
                        61..=63 => ids[3],
                        64 => ids[4],
                        _ => AIR,
                    };
                }
                occupied |= id != AIR;
                *cell = id;
            }
        }
        if cy <= 4 || occupied || (update && store.get(pos)?.is_some()) {
            if update
                && store.owns_base(pos)
                && store.get(pos)?.is_some_and(|old| {
                    old.iter()
                        .zip(&cells)
                        .all(|((_, id), &wanted)| id == wanted)
                })
            {
                continue;
            }
            store.put(pos, &Chunk::from_cells(&cells));
            if !update {
                // 每段游程六字节，其余估算为区块索引和写入缓冲。
                bytes += 64 + 6 * cells.windows(2).filter(|pair| pair[0] != pair[1]).count();
            }
        }
    }
    Ok(bytes)
}
