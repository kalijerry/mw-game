//! 整批任务在同一帧取快照。相邻网格大量重叠，共享句柄、光照状态和接缝步长每个区块只查一次。
//! 只在派发的调用栈上缓存，下一批重新读取，不能把旧光照或旧分环带到下一帧。
use super::*;

#[derive(Default)]
pub(in crate::streamer) struct BatchNeighbors(HashMap<ChunkPos, State>);

struct State {
    part: SharedChunk,
    edited: bool,
    step: Option<i32>,
}

impl BatchNeighbors {
    /// 只缓存已加载的区块，没载入的空洞和单份快照一样跳过。
    fn get(&mut self, stream: &ChunkStreamer, p: ChunkPos) -> Option<&mut State> {
        use std::collections::hash_map::Entry;
        match self.0.entry(p) {
            Entry::Occupied(e) => Some(e.into_mut()),
            Entry::Vacant(e) => {
                let mut part = stream.world.share_chunk(p)?;
                let stale = stream.waiting_light.contains(&p) || stream.lighting.contains_key(&p);
                if stale {
                    part.lit = None;
                }
                Some(e.insert(State {
                    edited: stale && part.light.is_some(),
                    part,
                    step: None,
                }))
            }
        }
    }

    /// 顺序与 World::share_around 一致。只有细网格需要把粗邻居读成空气。
    pub(super) fn prepare(
        &mut self,
        stream: &mut ChunkStreamer,
        pos: ChunkPos,
        step: i32,
    ) -> (Vec<SharedChunk>, Vec<ChunkPos>, HashSet<ChunkPos>) {
        let mut parts = Vec::with_capacity(27);
        let mut edited = Vec::new();
        let mut coarse = HashSet::new();
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let p = pos.offset([dx, dy, dz]);
                    let Some(state) = self.get(stream, p) else {
                        continue;
                    };
                    parts.push(state.part.clone());
                    if state.edited {
                        edited.push(p);
                    }
                    if step != 1 || p == pos || state.part.chunk.is_empty() {
                        continue;
                    }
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
        }
        (parts, edited, coarse)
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
            let mut expected = s.world.share_around(p, 1);
            let edited = s.estimate_stale(&mut expected, true);
            let coarse = s.coarse_around(p);
            assert!(coarse.contains(&middle));
            let (parts, changed, seams) = batch.prepare(&mut s, p, 1);
            assert_eq!((changed, seams), (edited, coarse));
            assert_eq!(parts.len(), expected.len());
            for (a, b) in parts.iter().zip(expected) {
                assert_eq!(a.pos, b.pos);
                assert!(Arc::ptr_eq(&a.chunk, &b.chunk));
                assert_eq!(a.light, b.light);
                assert_eq!(a.light_revision, b.light_revision);
                assert_eq!(a.cuts, b.cuts);
                assert_eq!(a.lit, b.lit);
            }
        }
        assert_eq!(batch.0.len(), 3);
    }
}
