//! 成批改动整体换上：爆炸这类一次跨许多区块的改动，先留着旧画面，
//! 等这一批的光照和网格都好了在同一帧交出去，画面上看不到区块边界，也不露空洞。
//!
//! 同一时间只有一批在建；建的过程中又来的改动攒成下一批。批内各网格取同一时刻的世界，
//! 接缝处的面因此对得上。光照迟迟不来时最多等 [`LIGHT_PATIENCE`] 次就先建，画面不会卡住。

use super::*;

/// 一批最多等光照几次 `update`。
const LIGHT_PATIENCE: u32 = 20;

struct Batch {
    chunks: Vec<ChunkPos>,
    dark: HashSet<ChunkPos>,
    waited: u32,
    sent: bool,
    cursor: usize,
    loaded: mw_world::world::LoadedStamp,
    asked: HashMap<ChunkPos, u64>,
    done: Vec<(ChunkPos, Option<ChunkMesh>)>,
}

#[derive(Default)]
pub(super) struct Groups {
    next: BTreeSet<ChunkPos>,
    open: Option<Batch>,
    held: HashSet<ChunkPos>,
}

impl Groups {
    /// 这个区块的画面正扣着等整批。
    pub(super) fn holds(&self, pos: &ChunkPos) -> bool {
        self.held.contains(pos) || self.next.contains(pos)
    }

    /// 只有已经发给当前批次的任务必须留到整批换上。下一批尚未发送。
    pub(super) fn requested(&self, pos: &ChunkPos) -> Option<&u64> {
        self.open.as_ref()?.asked.get(pos)
    }

    /// 这块的光照刚写好。
    pub(super) fn lit(&mut self, pos: ChunkPos) {
        if let Some(batch) = &mut self.open {
            batch.dark.remove(&pos);
        }
    }

    /// 这个网格结果是不是当前这批要的。
    pub(super) fn answers(&mut self, pos: ChunkPos, serial: u64) -> bool {
        let Some(batch) = &mut self.open else {
            return false;
        };
        if batch.asked.get(&pos) != Some(&serial) {
            return false;
        }
        batch.asked.remove(&pos);
        true
    }

    pub(super) fn keep(&mut self, pos: ChunkPos, mesh: Option<ChunkMesh>) {
        if let Some(batch) = &mut self.open {
            batch.done.push((pos, mesh));
        }
    }
}

impl ChunkStreamer {
    /// 把一个区块的新网格交出去；`None` 表示它现在没有可画的面。
    pub(super) fn show(&mut self, pos: ChunkPos, mesh: Option<ChunkMesh>, out: &mut StreamUpdate) {
        match mesh {
            Some(mesh) => {
                self.live.insert(pos);
                self.diag.mark(pos, StreamChunkStage::WaitUpload);
                out.meshes.push(mesh);
            }
            None => {
                self.diag.mark(pos, StreamChunkStage::Shown);
                if self.live.remove(&pos) {
                    out.removed.push([pos.x, pos.y, pos.z]);
                }
            }
        }
    }

    /// 等整批换上的交互仍保留优先级，但本次扫描无法取到，不应令扫描越过预算。
    pub(super) fn queued_interactions(&mut self) -> usize {
        let mut count = 0;
        self.interactive_dirty.retain(|p| {
            let pending = self.wanting_mesh.contains(p);
            if pending && !self.groups.holds(p) {
                count += 1;
            }
            pending
        });
        count
    }

    /// 刚做完一次跨区块的成批改动时调用：此刻待重建的区块归为一批，建齐了一起换上。
    pub fn swap_together(&mut self) {
        let dirty = self.world.take_dirty();
        self.groups.next.extend(dirty);
    }

    /// 还有没换上的批次。
    pub fn swap_pending(&self) -> bool {
        self.groups.open.is_some() || !self.groups.next.is_empty()
    }

    pub(super) fn step_group(&mut self, out: &mut StreamUpdate) {
        if self.groups.open.is_none() && !self.groups.next.is_empty() {
            self.open_batch();
        }
        let Some(mut batch) = self.groups.open.take() else {
            return;
        };
        if !batch.sent {
            batch.waited += 1;
            let calm =
                batch.dark.is_empty() && batch.chunks.iter().all(|p| !self.light_busy.contains(*p));
            if calm || batch.waited > LIGHT_PATIENCE {
                batch.sent = true;
            }
        }
        if batch.sent && batch.cursor < batch.chunks.len() {
            self.send_batch(&mut batch);
        }
        // 卸载掉的区块不会再有结果。
        if !batch.asked.is_empty() && !batch.loaded.matches(&self.world) {
            batch.asked.retain(|p, _| self.world.is_loaded(*p));
            batch.loaded = self.world.loaded_stamp();
        }
        if batch.sent && batch.cursor >= batch.chunks.len() && batch.asked.is_empty() {
            self.groups.held.clear();
            self.wanting_mesh.release();
            for (pos, mesh) in batch.done {
                if self.world.is_loaded(pos) {
                    self.show(pos, mesh, out);
                }
            }
        } else {
            self.groups.open = Some(batch);
        }
    }

    fn open_batch(&mut self) {
        let chunks: Vec<ChunkPos> = std::mem::take(&mut self.groups.next)
            .into_iter()
            .filter(|p| self.world.is_loaded(*p))
            .collect();
        self.waiting_light.extend(self.world.take_light_dirty());
        let dark = chunks
            .iter()
            .filter(|p| self.waiting_light.contains(p) || self.lighting.contains_key(p))
            .copied()
            .collect();
        self.groups.held = chunks.iter().copied().collect();
        self.groups.open = Some(Batch {
            chunks,
            dark,
            waited: 0,
            sent: false,
            cursor: 0,
            loaded: self.world.loaded_stamp(),
            asked: HashMap::new(),
            done: Vec::new(),
        });
    }

    /// 按与常规网格调度一致的单帧快照上限和时间预算分帧派发，避免大批改动单帧堵塞主线程。
    /// 已完成的网格仍暂存在 `batch.done`，整批派发并计算完成后仍于同一帧原子换上。
    fn send_batch(&mut self, batch: &mut Batch) {
        let (base, threads) = (self.cfg.max_snapshots, self.cfg.threads);
        let limit = self
            .depth
            .batch(base, threads, self.max_meshing(), self.meshing);
        let time = super::budget::Budget::new(super::jobs::SNAPSHOT_BUDGET);
        let mut jobs = Vec::new();
        let mut neighbors = mesh_jobs::BatchNeighbors::default();
        let mut checked = 0usize;
        while batch.cursor < batch.chunks.len() {
            if checked > 0 && (jobs.len() >= limit || time.spent()) {
                break;
            }
            let pos = batch.chunks[batch.cursor];
            batch.cursor += 1;
            checked += 1;
            let Some(empty) = self.world.chunk(pos).map(|c| c.is_empty()) else {
                continue;
            };
            // 邻居没载齐的留在常规队列里，等齐了再建。
            if !empty && !self.neighbours_present(pos) {
                continue;
            }
            self.wanting_mesh.remove(&pos);
            self.interactive_dirty.remove(&pos);
            if empty {
                self.serial += 1;
                self.latest.insert(pos, self.serial);
                // 没有面可画也算画好了。漏记的话远景会以为这里还空着，一直从这儿起画。
                self.metrics.on_meshed(pos);
                batch.done.push((pos, None));
            } else {
                let (serial, job) = self.prepare_with_neighbors(pos, true, Some(&mut neighbors));
                batch.asked.insert(pos, serial);
                jobs.push(job);
            }
        }
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Interactive, jobs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StreamConfig;
    use mw_world::{BlockDef, BlockId, Chunk, ChunkSource, FaceCullMesher, LocalPos, Registry};

    struct Deferred;
    impl ChunkSource for Deferred {
        fn generate(&self, _: ChunkPos) -> Chunk {
            unreachable!()
        }
        fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
            None
        }
        fn deferred(&self) -> bool {
            true
        }
    }

    #[test]
    fn large_batch_dispatches_within_snapshot_budget_without_dropping_chunks() {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let cfg = StreamConfig {
            threads: 1,
            radius_h: 4,
            radius_v: 2,
            max_snapshots: 2,
            ..StreamConfig::default()
        };
        let mut s = ChunkStreamer::new(
            Arc::new(Deferred),
            Arc::new(reg),
            Arc::new(FaceCullMesher),
            cfg,
        );
        let mut chunk = Chunk::default();
        chunk.set(LocalPos::new(1, 1, 1), BlockId(1));
        let positions: Vec<_> = (0..10).map(|x| ChunkPos::new(x, 0, 0)).collect();
        for &p in &positions {
            s.world_mut().insert_chunk(p, chunk.clone());
        }
        s.swap_together();
        s.open_batch();
        let mut batch = s.groups.open.take().expect("batch opened");
        let mut slices = 0usize;
        while batch.cursor < batch.chunks.len() {
            let cap = s.depth.batch(
                s.cfg.max_snapshots,
                s.cfg.threads,
                s.max_meshing(),
                s.meshing,
            );
            let before = batch.asked.len();
            s.send_batch(&mut batch);
            let added = batch.asked.len() - before;
            assert!(
                (1..=cap).contains(&added),
                "单帧派发量 {added} 超出上限 {cap}"
            );
            slices += 1;
        }
        assert!(slices >= 3, "10 个非空区块应分多帧派发，实际 {slices} 帧");
        assert_eq!(batch.asked.len(), positions.len());
        assert!(positions.iter().all(|p| batch.asked.contains_key(p)));
    }
}
