//! 流式加载的网格后台任务：挑出能建的区块，派发网格任务。

use super::budget::Budget;
use super::depth::Kind;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::light_jobs::{MIN_MISSES, MISS_BUDGET};
use super::*;
use crate::convert::part;
use crate::snapshot::Snapshot;
use mw_coord::coord;
use mw_scene::voxel::lamps::lamps_in;
use mw_world::{estimate_open, CoarseView, LodMesher, SharedChunk};

mod batch;
pub(super) use batch::BatchNeighbors;
#[cfg(test)]
mod tests;

impl ChunkStreamer {
    /// 让这些区块在下一次 `update` 里重建网格，方块没变但画法变了时用（如整体模型登记或撤销）。
    pub fn remesh(&mut self, chunks: impl IntoIterator<Item = ChunkPos>) {
        let loaded: Vec<_> = chunks
            .into_iter()
            .filter(|c| self.world.is_loaded(*c))
            .collect();
        self.wanting_mesh.extend(loaded);
    }

    /// 标记玩家直接编辑涉及的区块（含贴边邻区块），下次网格调度走 `Priority::Interactive`
    /// 并旁路 `max_meshing`。未显式标记的常规重建（如初始加载、LOD 切换）受 `max_meshing` 约束。
    pub fn mark_interactive(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        self.interactive_dirty.insert(c);
        let l = pos.local();
        let reach = |v: u8| match v {
            0 => -1,
            v if i32::from(v) == mw_world::CHUNK_SIZE - 1 => 1,
            _ => 0,
        };
        let (rx, ry, rz) = (reach(l.x), reach(l.y), reach(l.z));
        for dx in [0, rx] {
            for dy in [0, ry] {
                for dz in [0, rz] {
                    let n = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
                    if n != c && self.world.is_loaded(n) {
                        self.interactive_dirty.insert(n);
                    }
                }
            }
        }
    }

    /// 已经在屏上，而周围光照还没算完：等算完一次重建，不用中间结果反复重建。
    /// 还没上过屏的不等，先用估值画出来。
    fn shown_and_unsettled(&self, pos: ChunkPos) -> bool {
        let unsettled = |p| !self.world.light_settled(p) && self.world.is_loaded(p);
        self.live.contains(&pos) && (unsettled(pos) || neighbours(pos).any(unsettled))
    }

    /// 改过方块、新光照还没算完的区块按估值画：爆炸掏出来的面不会先黑一阵。
    /// 交互和成批任务还要把旧亮度往新打开的格子传，返回需要传播的区块。
    fn estimate_stale(&self, parts: &mut [SharedChunk], interactive: bool) -> Vec<ChunkPos> {
        if !interactive {
            // 常规任务已通过 ready，整个快照内都没有在途光照。只需让排队中的
            // 旧基线也参与直射天光估算，尚无基线的区块本来就会估算。
            debug_assert!(parts.iter().all(|p| !self.lighting.contains_key(&p.pos)));
            if !self.waiting_light.is_empty() {
                for p in parts {
                    if p.lit.is_some() && self.waiting_light.contains(&p.pos) {
                        p.lit = None;
                    }
                }
            }
            return Vec::new();
        }

        // 成批任务等得太久会带着在途光照派发，两处都要查。
        let mut edited = Vec::new();
        for p in parts {
            if self.waiting_light.contains(&p.pos) || self.lighting.contains_key(&p.pos) {
                p.lit = None;
                if p.light.is_some() {
                    edited.push(p.pos);
                }
            }
        }
        edited
    }

    /// 后台网格化并发上限（显式标记的玩家交互编辑可旁路）。
    pub(super) fn max_meshing(&self) -> usize {
        let threads = self.cfg.threads;
        self.depth
            .limit(Kind::Mesh, threads, (threads * 4).clamp(4, 32))
    }

    pub(super) fn request_meshes(&mut self, out: &mut StreamUpdate) {
        self.wanting_mesh.ensure_center(self.focus());
        self.queue_visible_ticketed();
        self.wanting_mesh.extend(self.world.take_dirty());
        let mut ahead = self.queued_interactions();
        let now = Instant::now();
        self.wanting_mesh.begin_scan(now, ahead > 0);
        let max_meshing = self.max_meshing();
        let (base, threads) = (self.cfg.max_snapshots, self.cfg.threads);
        let snapshots = (self.depth).batch(base, threads, max_meshing, self.meshing);
        let mut budget = snapshots;
        let time = Budget::new(self.depth.time_per_frame(SNAPSHOT_BUDGET));
        let scan = Budget::new(self.depth.time_per_frame(MISS_BUDGET));
        let mut deferred = Vec::new();
        let mut unready = Vec::new();
        let mut interactive_jobs = Vec::new();
        let mut urgent_jobs = Vec::new();
        // 只因看得太久而停下时，下一帧从停下的地方接着看，远处能建的才不会一直轮不到。
        // 还有玩家改动排在后面时不停，要一路看到它。
        let mut resume = false;
        while let Some(pos) = self.wanting_mesh.pop() {
            // 归某一批整体换上的，等那一批发完再按常规补。
            if self.groups.holds(&pos) {
                self.wanting_mesh.hold(pos);
                continue;
            }
            let interactive = self.interactive_dirty.contains(&pos);
            ahead -= usize::from(interactive);
            let Some(chunk) = self.world.chunk(pos) else {
                self.interactive_dirty.remove(&pos);
                continue;
            };
            if !self.needs_mesh(pos) {
                self.interactive_dirty.remove(&pos);
                if self.is_ticketed(pos) {
                    self.note_stale_ticket_mesh(pos);
                } else {
                    // 迟到的区块可能在卸载计划排好后才插入，队尾清空时仍在场。
                    self.deferred_mesh.insert(pos);
                }
                self.diag.mark(pos, StreamChunkStage::Shown);
                continue;
            }
            if chunk.is_empty() {
                self.interactive_dirty.remove(&pos);
                self.serial += 1;
                self.latest.insert(pos, self.serial);
                self.metrics.on_meshed(pos);
                self.diag.mark(pos, StreamChunkStage::Shown);
                if self.live.remove(&pos) {
                    let key = [pos.x, pos.y, pos.z];
                    let key64 = key.map(i64::from);
                    // 这一帧刚收到的旧网格不能再上屏。
                    out.meshes.retain(|m| m.key != key64);
                    out.removed.push(key);
                }
                continue;
            }
            if budget == 0 || (budget < snapshots && time.spent()) {
                deferred.push(pos);
                break;
            }
            if !interactive && self.meshing >= max_meshing {
                deferred.push(pos);
                if ahead == 0 {
                    break;
                }
                continue;
            }
            if !self.ready(pos) || (!interactive && self.shown_and_unsettled(pos)) {
                // 玩家改动的每帧都要看，不搁置。
                if interactive {
                    deferred.push(pos);
                    continue;
                }
                unready.push(pos);
                if unready.len() >= MIN_MISSES && ahead == 0 && scan.spent() {
                    resume = true;
                    break;
                }
                continue;
            }
            self.interactive_dirty.remove(&pos);
            budget -= 1;
            let (_, job) = self.prepare_mesh_job(pos, interactive);
            if interactive {
                interactive_jobs.push(job);
            } else {
                urgent_jobs.push(job);
            }
        }
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Interactive, interactive_jobs);
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Urgent, urgent_jobs);
        self.wanting_mesh.end_scan(now, unready, resume);
        self.wanting_mesh.extend(deferred);
        let s = self.stats();
        self.metrics.record_peaks(s);
    }

    /// 给 `pos` 准备一个网格任务，取此刻的世界；返回结果应带的序号与闭包。
    pub(super) fn prepare_mesh_job(
        &mut self,
        pos: ChunkPos,
        interactive: bool,
    ) -> (u64, crate::pool::Job) {
        self.prepare_with_neighbors(pos, interactive, None)
    }

    pub(super) fn prepare_with_neighbors(
        &mut self,
        pos: ChunkPos,
        interactive: bool,
        batch: Option<&mut BatchNeighbors>,
    ) -> (u64, crate::pool::Job) {
        self.serial += 1;
        let serial = self.serial;
        self.latest.insert(pos, serial);
        self.meshing += 1;
        if !self.draws(pos) {
            self.diag.mark(pos, StreamChunkStage::WaitMesh);
        }
        let step = self.step_at(pos);
        let (mut shared, edited, coarse) = if let Some(cache) = batch {
            cache.prepare(self, pos, step)
        } else {
            let coarse = if step == 1 {
                self.coarse_around(pos)
            } else {
                HashSet::new()
            };
            let mut shared = self.world.share_around(pos, 1);
            let edited = self.estimate_stale(&mut shared, interactive);
            (shared, edited, coarse)
        };
        if shared.iter().any(|p| p.lit.is_none()) {
            self.estimated_mesh.insert(pos);
        } else {
            self.estimated_mesh.remove(&pos);
        }
        let top = self.center.y + coord(self.cfg.radius_v) + coord(self.loader.hysteresis);
        let above = self.world.sky_cover(pos, &shared, top);
        self.mesh_step.insert(pos, step);
        let detail = self.finishes.settle(self.center, pos, step);
        let (mesher, registry, slots, tx, ns) = (
            if step > 1 {
                Arc::new(LodMesher::new(step)) as Arc<dyn ChunkMesher + Send + Sync>
            } else {
                Arc::clone(&self.mesher)
            },
            Arc::clone(&self.registry),
            Arc::clone(&self.slots),
            self.tx.clone(),
            Arc::clone(&self.worker_ns),
        );
        let decorator = Arc::clone(&self.mesher);
        let skirt = (step > 1).then_some(step as f32);
        let job: crate::pool::Job = Box::new(move || {
            mw_trace::zone!("区块.网格");
            let t = Instant::now();
            above.estimate(&mut shared, &*registry);
            // 只有成批换上和玩家改动这类网格要传开；加载途中的不值得花这个时间。
            if interactive {
                estimate_open(&mut shared, &edited, &*registry);
            }
            let snap = Snapshot::from_shared_at(pos, shared);
            let is_coarse = |c: ChunkPos| coarse.contains(&c);
            thread_local! {
                static MESH_OUT: std::cell::RefCell<mw_world::ChunkMesh> =
                    std::cell::RefCell::new(mw_world::ChunkMesh::default());
            }
            let (opaque, translucent) = MESH_OUT.with(|cell| {
                let mut m = cell.borrow_mut();
                if coarse.is_empty() {
                    mesher.mesh_detail_into(&snap, &*registry, pos, detail, &mut m);
                } else {
                    mesher.mesh_detail_into(
                        &CoarseView::new(&snap, &is_coarse),
                        &*registry,
                        pos,
                        detail,
                        &mut m,
                    );
                }
                decorator.decorate(pos, &mut m);
                track(&ns, 2, t);
                (
                    part(&m.opaque, &*slots, skirt),
                    part(&m.translucent, &*slots, None),
                )
            });
            let _ = tx.send(Msg::Meshed {
                pos,
                serial,
                opaque,
                translucent,
                lamps: lamps_in(&snap, pos, &*registry),
            });
        });
        (serial, job)
    }
}
