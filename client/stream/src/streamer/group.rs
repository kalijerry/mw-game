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
                self.send_batch(&mut batch);
            }
        }
        // 卸载掉的区块不会再有结果。
        if !batch.asked.is_empty() && !batch.loaded.matches(&self.world) {
            batch.asked.retain(|p, _| self.world.is_loaded(*p));
            batch.loaded = self.world.loaded_stamp();
        }
        if batch.sent && batch.asked.is_empty() {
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
            loaded: self.world.loaded_stamp(),
            asked: HashMap::new(),
            done: Vec::new(),
        });
    }

    fn send_batch(&mut self, batch: &mut Batch) {
        batch.sent = true;
        let mut jobs = Vec::new();
        let mut neighbors = mesh_jobs::BatchNeighbors::default();
        for &pos in &batch.chunks {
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
