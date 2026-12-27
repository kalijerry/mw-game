//! 远外域里摆好一座前哨控制台。

use super::{floored, put, HOME};
use anyhow::Result;
use mw_coord::Coord;
use mw_save::{ChunkStore, DirStore};
use mw_world::{Chunk, ChunkPos, Registry};

/// 外域的前哨控制台。
pub const OUTPOST: [Coord; 3] = [1, 1, 1];

/// 把远外域出生处换成带控制台的平地。
pub fn write(store: &mut DirStore, blocks: &Registry) -> Result<()> {
    let mut floor = floored(blocks);
    put(&mut floor, blocks, OUTPOST, mw_voyage::outpost::CONSOLE);
    // 落脚点从 y=1 往上找，出生处和信标处垫一层。
    for at in [[0, 1, 0], [2, 1, 0]] {
        put(&mut floor, blocks, at, "base:stone");
    }
    let far = mw_worldgen::dimension::DimensionId::parse(mw_voyage::FAR_DIMENSION)
        .map_err(anyhow::Error::msg)?;
    store.in_dimension(&far.file_slug(), |s| {
        s.put(HOME, &floor);
        for y in 1..8 {
            s.put(ChunkPos::new(0, y, 0), &Chunk::default());
        }
    });
    Ok(())
}
