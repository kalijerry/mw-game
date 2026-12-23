//! 真方块已经画到多远：远景据此决定从哪里接手。

use super::ChunkStreamer;
use mw_coord::{coord, delta};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::ops::RangeInclusive;

impl ChunkStreamer {
    /// 从水平位置 `from`（方块）到最近一列还没画好的区块的水平距离。
    ///
    /// `layers` 是要求画好的区块高度（通常是地表所在的几层），与加载范围不相交时不作要求。
    /// 全画好时返回视距少一圈，和加载边缘留出重叠。远景从这个距离起画，
    /// 刚传送完区块没到时，空出来的地方由它顶上。
    pub fn drawn_reach(&self, from: [f64; 2], layers: RangeInclusive<i32>) -> f32 {
        let size = f64::from(CHUNK_SIZE);
        let mut reach = f64::from((self.cfg.radius_h - 1).max(1)) * size;
        let rv = coord(self.cfg.radius_v);
        let low = coord(*layers.start()).max(self.center.y - rv);
        let high = coord(*layers.end()).min(self.center.y + rv);
        if low > high {
            return reach as f32;
        }
        let span = self.cfg.radius_h;
        for dx in -span..=span {
            for dz in -span..=span {
                let pos = self.center.offset([dx, 0, dz]);
                // 这一列离 `from` 最近的水平距离。
                let gap = |chunk: mw_coord::Coord, at: f64| {
                    let here = (at / size).floor();
                    let near = at - here * size;
                    let steps = f64::from(delta(chunk, here as mw_coord::Coord));
                    let low = steps * size - near;
                    low.max(-(low + size)).max(0.0)
                };
                let away = gap(pos.x, from[0]).hypot(gap(pos.z, from[1]));
                if away >= reach {
                    continue;
                }
                let mut y = low;
                while y <= high {
                    let at = ChunkPos::new(pos.x, y, pos.z);
                    if self.within_view(at, 0) && !self.is_chunk_meshed(at) {
                        reach = away;
                        break;
                    }
                    y += 1;
                }
            }
        }
        reach as f32
    }
}

#[cfg(test)]
mod tests {
    use crate::{ChunkStreamer, StreamConfig};
    use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
    use std::sync::Arc;

    struct EmptySrc;
    impl ChunkSource for EmptySrc {
        fn generate(&self, _pos: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    #[test]
    fn reach_grows_from_nothing_to_the_view_edge() {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let cfg = StreamConfig {
            threads: 2,
            radius_h: 4,
            radius_v: 2,
            ..StreamConfig::default()
        };
        let mut s = ChunkStreamer::new(
            Arc::new(EmptySrc),
            Arc::new(reg),
            Arc::new(FaceCullMesher),
            cfg,
        );
        let at = [8.0, 8.0];
        assert_eq!(s.drawn_reach(at, 0..=1), 0.0, "什么都没载入");
        assert_eq!(s.drawn_reach(at, 20..=22), 48.0, "这几层本来就不载入");
        let done = (0..2000).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            s.update(BlockPos::new(8, 8, 8));
            s.drawn_reach(at, 0..=1) == 48.0
        });
        assert!(done, "载完后应到视距少一圈");
    }
}
