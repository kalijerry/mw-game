//! 某一列下什么：单机按种子算，联机读服务端随区块发来的气候标记。

use crate::game::VoxelGame;
use mw_world::{column_precipitation, coord, ChunkPos, ChunkSource, Coord};
use mw_world::{Precipitation, CHUNK_SIZE};
use std::sync::Arc;

/// 按列查地区降水种类（不含高山降雪）。
pub(crate) type Lookup = Arc<dyn Fn(Coord, Coord) -> Precipitation + Send + Sync>;

/// 气候标记与高度无关，读地表附近区块的那一份即可；还没收到时按下雨处理。
pub(crate) fn remote(source: Arc<dyn ChunkSource + Send + Sync>) -> Lookup {
    Arc::new(move |x, z| {
        let size = CHUNK_SIZE;
        (0..16)
            .find_map(|cy| {
                let pos = ChunkPos::new(x.div_euclid(coord(size)), cy, z.div_euclid(coord(size)));
                source.water_tones(pos)
            })
            .map_or(Precipitation::Rain, |t| {
                column_precipitation(
                    &t,
                    x.rem_euclid(coord(size)) as i32,
                    z.rem_euclid(coord(size)) as i32,
                )
            })
    })
}

impl VoxelGame {
    /// 当前维度里 `(x, z)` 列所在地区下什么（不含高山降雪，见
    /// [`Precipitation::at_height`]）。
    pub fn precipitation_at(&self, x: Coord, z: Coord) -> Precipitation {
        (self.dim.precipitation)(x, z)
    }
}
