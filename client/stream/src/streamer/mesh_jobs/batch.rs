//! 整批任务在同一帧取快照。相邻网格大量重叠，光照状态和接缝步长每个区块只查一次。
//! 只在派发的调用栈上缓存，下一批重新读取，不能把旧光照或旧分环带到下一帧。
use super::*;

#[derive(Default)]
pub(in crate::streamer) struct BatchNeighbors(HashMap<ChunkPos, State>);

struct State {
    stale: bool,
    step: Option<i32>,
}

impl BatchNeighbors {
    /// 和单份任务相同，保留快照原来的次序，只有细网格需要把粗邻居读成空气。
    pub(super) fn prepare(
        &mut self,
        stream: &mut ChunkStreamer,
        pos: ChunkPos,
        step: i32,
        parts: &mut [SharedChunk],
    ) -> (Vec<ChunkPos>, HashSet<ChunkPos>) {
        let mut edited = Vec::new();
        let mut coarse = HashSet::new();
        for part in parts {
            let p = part.pos;
            let state = self.0.entry(p).or_insert_with(|| State {
                stale: stream.waiting_light.contains(&p) || stream.lighting.contains_key(&p),
                step: None,
            });
            if state.stale {
                part.lit = None;
                if part.light.is_some() {
                    edited.push(p);
                }
            }
            if step == 1 && p != pos && !part.chunk.is_empty() {
                let adjacent = state.step.get_or_insert_with(|| {
                    let stride = stream.step_at(p);
                    stream.mesh_step.insert(p, stride);
                    stride
                });
                if *adjacent > 1 {
                    coarse.insert(p);
                }
            }
        }
        (edited, coarse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streamer::mesh_jobs::tests::{settled, stream, HOME};

    #[test]
    fn overlapping_snapshots_match_independent_lookups() {
        let mut s = stream();
        s.cfg.lod = vec![crate::LodRing { from: 1, step: 2 }];
        let middle = HOME.offset([1, 0, 0]);
        let end = HOME.offset([2, 0, 0]);
        for p in [HOME, middle, end] {
            settled(&mut s, p);
        }
        s.lighting.insert(middle, 1);
        s.waiting_light.insert(HOME);
        let mut batch = BatchNeighbors::default();
        for p in [HOME, end] {
            let mut parts = s.world.share_around(p, 1);
            let mut expected = parts.clone();
            let edited = s.estimate_stale(&mut expected, true);
            let coarse = s.coarse_around(p);
            assert!(coarse.contains(&middle));
            assert_eq!(batch.prepare(&mut s, p, 1, &mut parts), (edited, coarse));
            for (a, b) in parts.iter().zip(expected) {
                assert_eq!(a.lit, b.lit);
            }
        }
        assert_eq!(batch.0.len(), 3);
    }
}
