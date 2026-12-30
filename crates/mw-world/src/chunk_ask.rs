//! 设备站点收到区块加载事件时的两个快速判断：区块里有没有自己的方块、自己有没有记着里面的格子。
//! 绝大多数区块两样都没有，不必逐格读四千次。

use crate::coords::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
use crate::{BlockAccess, BlockId, Chunk};
use mw_coord::{coord, Coord};
use std::ops::Range;

impl Chunk {
    /// 按线性下标升序访问所有满足 `wanted` 的方块。先查调色板，再整行跳过不含目标的行。
    pub fn for_each_matching(
        &self,
        mut wanted: impl FnMut(BlockId) -> bool,
        mut f: impl FnMut(LocalPos, BlockId),
    ) {
        let palette = self.palette();
        let codes: Vec<usize> = self
            .present_indexed()
            .filter_map(|(i, block)| wanted(block).then_some(i))
            .collect();
        if codes.is_empty() {
            return;
        }
        if let Some(block) = self.uniform() {
            for i in 0..CHUNK_VOLUME {
                f(LocalPos::from_index(i), block);
            }
            return;
        }
        for r in 0..CHUNK_VOLUME / 16 {
            if self.row_has(r, &codes) {
                for (x, code) in self.palette_row(r).into_iter().enumerate() {
                    let idx = usize::from(code);
                    let hit = if codes.len() <= 8 {
                        codes.contains(&idx)
                    } else {
                        wanted(palette[idx])
                    };
                    if hit {
                        f(LocalPos::from_index(r * 16 + x), palette[idx]);
                    }
                }
            }
        }
    }
}

/// 这个区块里可不可能有满足 `wanted` 的方块。只看现有的方块种类，不逐格读；
/// 拿不到整块时（没载入，或视图只答得出几格）答是，由调用方照常逐格去读。
pub fn chunk_may_have<W: BlockAccess + ?Sized>(
    world: &W,
    chunk: ChunkPos,
    wanted: impl FnMut(BlockId) -> bool,
) -> bool {
    world
        .chunk_ref(chunk)
        .is_none_or(|c| c.present().any(wanted))
}

/// 与这个区块同一段 x 的坐标范围，用来从按坐标排序的表里取候选；取出后还要比对 [`BlockPos::chunk`]。
pub fn chunk_slab(chunk: ChunkPos) -> Range<BlockPos> {
    let x = chunk.origin().x;
    let edge = |x| BlockPos::new(x, Coord::MIN, Coord::MIN);
    edge(x)..edge(x.saturating_add(coord(CHUNK_SIZE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn collect_matching(
        chunk: &Chunk,
        mut wanted: impl FnMut(BlockId) -> bool,
    ) -> Vec<(LocalPos, BlockId)> {
        let mut out = Vec::new();
        chunk.for_each_matching(&mut wanted, |p, b| out.push((p, b)));
        out
    }

    #[test]
    fn for_each_matching_matches_full_iter_including_uniform_and_condensed() {
        let (stone, a, b, c) = (BlockId(1), BlockId(7), BlockId(9), BlockId(12));
        let uniform = Chunk::filled(a);
        assert_eq!(
            collect_matching(&uniform, |id| id == a),
            uniform.iter().collect::<Vec<_>>()
        );
        assert!(collect_matching(&uniform, |id| id == b).is_empty());

        let mut chunk = Chunk::filled(stone);
        let p0 = LocalPos::new(1, 2, 3);
        let p1 = LocalPos::new(15, 0, 15);
        let p2 = LocalPos::new(4, 15, 8);
        chunk.set(p0, a);
        chunk.set(p1, b);
        chunk.set(p2, c);
        chunk.set(p2, stone); // c 变成调色板里的零计数旧项。
        let want = |id| id == a || id == b || id == c;
        let expected: Vec<_> = chunk.iter().filter(|&(_, id)| want(id)).collect();
        assert_eq!(collect_matching(&chunk, want), expected);
        chunk.condense();
        assert_eq!(collect_matching(&chunk, want), expected);

        // 超过 8 种匹配方块时走调色板回查分支。
        let mut wide = Chunk::filled(stone);
        for i in 0..12u8 {
            wide.set(
                LocalPos::new(i % CHUNK_SIZE as u8, i / 4, 2),
                BlockId(20 + u32::from(i)),
            );
        }
        let want_wide = |id: BlockId| id.0 >= 20;
        let expected_wide: Vec<_> = wide.iter().filter(|&(_, id)| want_wide(id)).collect();
        assert_eq!(collect_matching(&wide, want_wide), expected_wide);
    }

    #[test]
    fn asks_about_blocks_that_are_still_there() {
        let (at, away) = (ChunkPos::new(-1, 0, 2), ChunkPos::new(5, 0, 0));
        let (stone, lamp) = (BlockId(1), BlockId(7));
        let mut world = World::new();
        world.insert_chunk(at, Chunk::filled(stone));
        let has = |w: &World| chunk_may_have(w, at, |b| b == lamp);
        assert!(!has(&world));
        let cell = at.origin().offset([3, 4, 5]);
        world.set_block(cell, lamp);
        assert!(has(&world));
        world.set_block(cell, stone);
        assert!(!has(&world), "拆掉后调色板里的旧项不算");
        assert!(chunk_may_have(&world, away, |_| false), "没载入的说不准");
    }

    #[test]
    fn the_slab_covers_every_cell_of_the_chunk() {
        let at = ChunkPos::new(-1, 3, 2);
        let slab = chunk_slab(at);
        let last = at.origin().offset([15, 15, 15]);
        assert!(slab.contains(&at.origin()) && slab.contains(&last));
        assert!(!slab.contains(&at.origin().offset([-1, 0, 0])));
        assert!(!slab.contains(&at.origin().offset([16, 0, 0])));
    }
}
