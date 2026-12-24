//! 生物走动和下落时逐格看地形。规则按方块编号预先备好，同一区块连着看时不重查区块表。

use crate::authority::block_table::BlockTable;
use crate::authority::presence::TerrainView;
use mw_behavior::Cell;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Coord};
use std::cell::Cell as Slot;
use std::collections::BTreeMap;

/// 某一刻的地形，按生物的规矩读。
pub(super) struct Ground<'a> {
    chunks: &'a BTreeMap<ChunkPos, Chunk>,
    table: &'a BlockTable,
    /// 最近看过的区块。一只生物一步里看的格子几乎都在同一个区块。
    last: Slot<Option<(ChunkPos, &'a Chunk)>>,
}

impl<'a> Ground<'a> {
    pub fn new(chunks: &'a BTreeMap<ChunkPos, Chunk>, table: &'a BlockTable) -> Self {
        Self {
            chunks,
            table,
            last: Slot::new(None),
        }
    }

    /// `p` 那一格是什么方块；区块没载入返回 `None`。
    pub fn block(&self, p: [Coord; 3]) -> Option<BlockId> {
        let pos = BlockPos::new(p[0], p[1], p[2]);
        let home = pos.chunk();
        let chunk = match self.last.get() {
            Some((at, chunk)) if at == home => chunk,
            _ => {
                let chunk = self.chunks.get(&home)?;
                self.last.set(Some((home, chunk)));
                chunk
            }
        };
        Some(chunk.get(pos.local()))
    }

    /// `p` 那一格的 `id` 在生物看来是什么。整机按真实外形，要连着邻格看。
    pub fn cell(&self, p: [Coord; 3], id: BlockId) -> Cell {
        let (whole, body) = self.table.tread(id);
        if !body {
            return whole;
        }
        let pos = BlockPos::new(p[0], p[1], p[2]);
        let top = self.table.hull_top(&TerrainView(self.chunks), pos);
        top.map_or(whole, Cell::up_to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::block_table::reference;
    use mw_world::{BlockRegistry, AIR};

    /// 每种方块都摆一格，逐格和“按名字查”的读数对照；机器主格四周也摆满它自己的填充格。
    #[test]
    fn every_block_reads_the_same_as_looking_it_up_by_name() {
        let reference = reference().unwrap();
        let mut names: Vec<String> = (0..reference.len() as u32)
            .map(|i| reference.def(BlockId(i)).unwrap().name.clone())
            .collect();
        names.push("other:unknown".into());
        let items = mw_sandbox::builtin().unwrap().0;
        let table = BlockTable::build(&names, &items).unwrap();
        let mut chunks = BTreeMap::new();
        let mut put = |p: [Coord; 3], id: BlockId| {
            let pos = BlockPos::new(p[0], p[1], p[2]);
            let chunk: &mut Chunk = chunks.entry(pos.chunk()).or_default();
            chunk.set(pos.local(), id);
        };
        let mut spots = Vec::new();
        for i in 0..names.len() as u32 {
            let at = [Coord::from(i) * 16 - 400, 0, 0];
            spots.push(at);
            put(at, BlockId(i));
            if let Some(mw_world::Body::Home(cells)) = table.body(BlockId(i)) {
                for c in cells.iter() {
                    let [x, y, z] = c.at.map(Coord::from);
                    let to = [at[0] + x, at[1] + y, at[2] + z];
                    let fill = table.id(&mw_world::body::fill_name(c.link));
                    if let Some(fill) = fill.filter(|_| to != at) {
                        put(to, fill);
                        spots.push(to);
                    }
                }
            }
        }
        let ground = Ground::new(&chunks, &table);
        let mut shaped = 0;
        for p in spots {
            let pos = BlockPos::new(p[0], p[1], p[2]);
            let id = chunks[&pos.chunk()].get(pos.local());
            let found = reference.lookup(&names[id.0 as usize]);
            let whole = Cell::whole(
                id != AIR && found.is_none_or(|b| reference.is_solid(b)),
                found.is_some_and(|b| reference.is_liquid(b)),
            );
            let top = table.hull_top(&TerrainView(&chunks), pos);
            shaped += usize::from(top.is_some());
            let want = top.map_or(whole, Cell::up_to);
            assert_eq!(ground.block(p), Some(id));
            assert_eq!(ground.cell(p, id), want, "{}", names[id.0 as usize]);
        }
        assert!(shaped > 50, "整机的格子 {shaped}");
        assert_eq!(ground.block([0, 900, 0]), None);
    }
}
