//! 真方块已经画到多远：远景据此决定从哪里接手。

use super::ChunkStreamer;
use mw_coord::{coord, delta};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::ops::RangeInclusive;
use std::sync::Mutex;

#[derive(PartialEq)]
struct Query {
    center: ChunkPos,
    from: [u64; 2],
    radii: [i32; 2],
    layers: [i32; 2],
}

#[derive(Default)]
pub(super) struct ReachCache {
    last: Mutex<Option<(Query, f32)>>,
    #[cfg(test)]
    columns: std::sync::atomic::AtomicUsize,
}

impl ReachCache {
    pub(super) fn invalidate(&mut self) {
        if let Ok(last) = self.last.get_mut() {
            *last = None;
        }
    }
}

impl ChunkStreamer {
    /// 从水平位置 `from`（方块）到最近一列还没画好的区块的水平距离。
    ///
    /// `layers` 是要求画好的区块高度（通常是地表所在的几层），与加载范围不相交时不作要求。
    /// 全画好时返回视距少一圈，和加载边缘留出重叠。远景从这个距离起画，
    /// 刚传送完区块没到时，空出来的地方由它顶上。
    pub fn drawn_reach(&self, from: [f64; 2], layers: RangeInclusive<i32>) -> f32 {
        let key = Query {
            center: self.center,
            from: from.map(f64::to_bits),
            radii: [self.cfg.radius_h, self.cfg.radius_v],
            layers: [*layers.start(), *layers.end()],
        };
        let cache = &self.metrics.reach.last;
        if let Ok(last) = cache.try_lock() {
            if let Some((_, reach)) = last.as_ref().filter(|(k, _)| *k == key) {
                return *reach;
            }
        }
        // 扫描期间不持锁。就绪集合只能通过独占借用修改，并同时清空缓存。
        let reach = self.scan_reach(from, layers);
        if let Ok(mut last) = cache.try_lock() {
            *last = Some((key, reach));
        }
        reach
    }

    fn scan_reach(&self, from: [f64; 2], layers: RangeInclusive<i32>) -> f32 {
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
                #[cfg(test)]
                self.metrics
                    .reach
                    .columns
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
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

    fn stream() -> ChunkStreamer {
        ChunkStreamer::new(
            Arc::new(EmptySrc),
            Arc::new(Registry::new()),
            Arc::new(FaceCullMesher),
            StreamConfig {
                threads: 1,
                radius_h: 4,
                radius_v: 1,
                ..StreamConfig::default()
            },
        )
    }

    fn columns(s: &ChunkStreamer) -> usize {
        s.metrics
            .reach
            .columns
            .swap(0, std::sync::atomic::Ordering::Relaxed)
    }

    #[test]
    fn stationary_view_scans_once_in_600_frames() {
        fn send_sync<T: Send + Sync>() {}
        send_sync::<super::ReachCache>();
        let mut s = stream();
        s.set_view(64, 4);
        let at = [8.0, 8.0];
        let mut baseline = 0;
        let mut cached = 0;
        for _ in 0..600 {
            let expected = s.scan_reach(at, 0..=0);
            baseline += columns(&s);
            assert_eq!(s.drawn_reach(at, 0..=0), expected);
            cached += columns(&s);
        }
        assert_eq!(baseline, 9_984_600);
        assert_eq!(cached, 16_641);
    }

    #[test]
    fn reach_tracks_exact_inputs_and_mesh_membership() {
        let mut s = stream();
        let hole = ChunkPos::new(1, 0, 0);
        for x in -4..=4 {
            for z in -4..=4 {
                let p = ChunkPos::new(x, 0, z);
                if p != hole {
                    s.metrics.on_meshed(p);
                }
            }
        }
        let check = |s: &ChunkStreamer, x, layers: std::ops::RangeInclusive<i32>, visits| {
            let at = [x, 8.0];
            let expected = s.scan_reach(at, layers.clone());
            columns(s);
            let actual = s.drawn_reach(at, layers);
            assert_eq!(actual, expected);
            assert_eq!(columns(s), visits);
            actual
        };
        assert_eq!(check(&s, 8.0, 0..=0, 81), 8.0);
        assert_eq!(check(&s, 8.5, 0..=0, 81), 7.5);
        s.metrics.on_loaded(hole);
        s.metrics.on_meshed(s.center);
        check(&s, 8.5, 0..=0, 0);
        s.metrics.on_meshed(hole);
        assert_eq!(check(&s, 8.5, 0..=0, 81), 48.0);
        s.metrics.on_unloaded(hole);
        assert_eq!(check(&s, 8.5, 0..=0, 81), 7.5);
        s.metrics.on_meshed(hole);
        check(&s, 8.5, 0..=0, 81);
        s.metrics.on_loaded(hole);
        assert_eq!(check(&s, 8.5, 0..=0, 81), 7.5);
        check(&s, 8.5, 2..=2, 0);
        s.set_vertical(2);
        check(&s, 8.5, 2..=2, 81);
        s.set_view(3, 3);
        check(&s, 8.5, 2..=2, 49);
        s.center = ChunkPos::new(-100, 0, 0);
        check(&s, 8.5, 2..=2, 49);
        check(&s, -1599.0, 2..=2, 49);
        check(&s, -1599.0, 2..=2, 0);
        let mut other = stream();
        other.center = s.center;
        other.set_vertical(2);
        other.set_view(3, 3);
        other.metrics.on_meshed(ChunkPos::new(-100, 2, 0));
        assert_eq!(check(&other, -1599.0, 2..=2, 49), 1.0);
    }
}
