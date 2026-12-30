//! 第二处观察点：玩家坐着不动、镜头看向远处时（如指挥视角），在那附近另外加载一圈区块。
//!
//! 玩家周围照常保留；观察点撤掉后，多出来的区块走正常的卸载流程。
//!
//! 另有一组“留住”的区块（如施工中的工地）：指名哪些就加载哪些，数量由调用方限制。

use super::tickets::inside;
use super::{ChunkStreamer, StreamUpdate};
use mw_coord::Coord;
use mw_world::{BlockPos, ChunkLoader, ChunkPos};
use std::collections::HashSet;

mod edge;

/// 观察点周围加载的最大水平半径（区块）。
const RADIUS: i32 = 9;

#[derive(Default)]
pub(super) struct Watch {
    at: Option<ChunkPos>,
    offsets: Vec<[i32; 3]>,
    cursor: usize,
    held: HashSet<ChunkPos>,
}

impl ChunkStreamer {
    pub(super) fn has_watch(&self) -> bool {
        self.watch.at.is_some()
    }

    /// 设置或撤销观察点（世界坐标）。可以每帧调用，所在区块没变时什么也不做。
    pub fn set_watch(&mut self, at: Option<BlockPos>) {
        let at = at.map(BlockPos::chunk);
        if self.watch.at == at {
            return;
        }
        self.watch.at = at;
        self.watch.cursor = 0;
        self.watch.offsets = match at {
            Some(_) => ChunkLoader::sorted_offsets(self.watch_radius(), self.cfg.radius_v),
            None => Vec::new(),
        };
        // 下一次 update 立刻重新规划加载、卸载和网格粗细。
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
        self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 让这些区块不论离玩家多远都保持加载；每次给出完整的一组，空组即撤销。
    pub fn set_hold(&mut self, chunks: impl IntoIterator<Item = ChunkPos>) {
        let held: HashSet<ChunkPos> = chunks.into_iter().collect();
        if held != self.watch.held {
            self.watch.held = held;
            self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
            self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        }
    }

    fn watch_radius(&self) -> i32 {
        self.cfg.radius_h.min(RADIUS)
    }

    /// `p` 是否被留住，或在观察点的加载范围内；`slack` 是卸载滞后量。
    pub(super) fn watched(&self, p: ChunkPos, slack: i32) -> bool {
        if self.watch.held.contains(&p) {
            return true;
        }
        let Some(at) = self.watch.at else {
            return false;
        };
        inside(
            p,
            at,
            self.watch_radius() + slack,
            self.cfg.radius_v + slack,
        )
    }

    /// 给 `p` 选网格粗细时以哪里为中心：观察点附近按观察点算，保持细网格。
    pub(super) fn detail_center(&self, p: ChunkPos) -> ChunkPos {
        match self.watch.at {
            Some(at) if self.watched(p, 0) => at,
            _ if self.watch.held.contains(&p) => p,
            _ => self.center,
        }
    }

    /// 观察点附近还没加载的区块：先于玩家周围派发，那是正在看的地方。
    pub(super) fn request_watched(&mut self) {
        let waiting: Vec<ChunkPos> = self
            .watch
            .held
            .iter()
            .filter(|p| !self.world.is_loaded(**p) && !self.generating.contains(p))
            .take(self.max_generating().saturating_sub(self.generating.len()))
            .copied()
            .collect();
        for pos in waiting {
            self.request_chunk(pos);
        }
        let Some(at) = self.watch.at else {
            return;
        };
        while self.generating.len() < self.max_generating() {
            let Some(&[dx, dy, dz]) = self.watch.offsets.get(self.watch.cursor) else {
                break;
            };
            self.watch.cursor += 1;
            self.request_chunk(at.offset([dx, dy, dz]));
        }
    }

    /// 旧视野还在分帧卸载时，观察点也照常重试缺块。
    pub(super) fn retry_watched(&mut self) {
        if self.watch.cursor >= self.watch.offsets.len() {
            self.watch.cursor = 0;
        }
    }

    /// 这次要卸载的区块：既离玩家远，也离观察点远。
    pub(super) fn planned_unload(&self, edge: Option<ChunkPos>) -> Vec<ChunkPos> {
        let slack = self.loader.hysteresis;
        let mut list = match edge {
            Some(from) => self.departing_chunks(from),
            None => self.loader.plan_unload(&self.world, self.center_block()),
        };
        list.retain(|p| !self.watched(*p, slack) && !self.is_ticketed(*p));
        list
    }

    pub(super) fn unload(&mut self, list: &[ChunkPos], out: &mut StreamUpdate) {
        self.unload_with(list, true, out);
    }

    pub(super) fn unload_with(
        &mut self,
        list: &[ChunkPos],
        cache_clean: bool,
        out: &mut StreamUpdate,
    ) {
        // 传送或缩小视距时也限制临时区块的数量，保持缓存和存档的交还顺序。
        for batch in list.chunks(1024) {
            for (pos, chunk, modified) in self.world.remove_chunks(batch) {
                if modified {
                    self.clean_cache.remove(pos);
                    out.evicted.push((pos, chunk));
                } else if cache_clean && !self.source.deferred() {
                    self.clean_cache.insert(pos, chunk);
                } else {
                    self.clean_cache.remove(pos);
                }
            }
        }
        // 撤销请求还可能只有在途任务，未加载的位置也要清理。
        for &pos in list {
            self.latest.remove(&pos);
            self.uploads.remove(pos);
            self.groups.forget(pos);
            self.mesh_step.remove(&pos);
            self.estimated_mesh.remove(&pos);
            self.finishes.forget(pos);
            self.wanting_mesh.remove(&pos);
            self.deferred_mesh.remove(&pos);
            self.boundary_light.remove(&pos);
            self.interactive_dirty.remove(&pos);
            self.waiting_light.remove(&pos);
            self.metrics.on_unloaded(pos);
            self.diag.remove(pos);
            if self.live.remove(&pos) {
                out.removed.push([pos.x, pos.y, pos.z]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StreamConfig;
    use mw_world::{BlockDef, Chunk, ChunkSource, FaceCullMesher, Registry};
    use std::sync::Arc;

    struct EmptySrc;
    impl ChunkSource for EmptySrc {
        fn generate(&self, _pos: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    #[test]
    fn a_watched_spot_loads_and_is_dropped_again() {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let cfg = StreamConfig {
            threads: 2,
            radius_h: 2,
            radius_v: 1,
            ..StreamConfig::default()
        };
        let mut s = ChunkStreamer::new(
            Arc::new(EmptySrc),
            Arc::new(reg),
            Arc::new(FaceCullMesher),
            cfg,
        );
        let home = BlockPos::new(8, 8, 8);
        let far = BlockPos::new(8 + 20 * 16, 8, 8);
        let run = |s: &mut ChunkStreamer, want: bool| {
            (0..2000).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(1));
                s.update(home);
                s.world().is_loaded(far.chunk()) == want && s.world().is_loaded(home.chunk())
            })
        };
        s.set_watch(Some(far));
        assert!(run(&mut s, true), "观察点的区块没有载入");
        s.set_watch(None);
        assert!(run(&mut s, false), "撤掉观察点后区块没有卸载");
        s.set_hold([far.chunk()]);
        assert!(run(&mut s, true), "留住的区块没有载入");
        s.set_hold([]);
        assert!(run(&mut s, false), "撤掉后区块没有卸载");
    }
}
