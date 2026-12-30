//! 流式加载的后台任务公共逻辑：范围判定、生成请求与结果放入世界。

mod coverage;

use super::budget::Budget;
use super::depth::Kind;
use super::*;
use mw_coord::coord;
use std::sync::atomic::Ordering;

/// 一帧里把新区块放入世界的时间预算。
const INSERT_BUDGET: Duration = Duration::from_micros(500);
/// 一帧里复制光照和网格快照的时间预算（光照和网格各一份），按 8 毫秒一帧算，帧更长时按比例增加。
pub(super) const SNAPSHOT_BUDGET: Duration = Duration::from_micros(1000);

/// 区块由宿主送来时，每帧至多报这么多块：够凑满两批，又不至于让主线程反复空跑。
pub(super) const DEFERRED_MOST: usize = 256;

impl ChunkStreamer {
    /// 取走自上次以来改过的已加载区块的副本，供定时存档。区块仍留在世界里。
    pub fn take_modified(&mut self) -> Vec<(ChunkPos, Chunk)> {
        let list = self.world.take_modified();
        let world = &self.world;
        list.into_iter()
            .filter_map(|p| world.chunk(p).map(|c| (p, c.clone())))
            .collect()
    }

    /// 立即撤销地形、网格及在途结果。下一帧通知渲染器移除。
    pub fn revoke(&mut self, pos: ChunkPos) {
        let mut out = StreamUpdate::default();
        // 撤销不经过分帧卸载。只撤回在途请求时，邻块的遮挡没有变化。
        if self.world.is_loaded(pos) {
            for face in mw_world::Face::ALL {
                let n = pos.neighbor(face);
                if self.world.chunk(n).is_none_or(|chunk| chunk.is_empty()) {
                    continue;
                }
                // 远处保活的区块等走近后再建，避免被同帧的成批改动取走。
                if self.is_ticketed(n) && !self.needs_mesh(n) {
                    self.note_stale_ticket_mesh(n);
                } else {
                    self.world.mark_mesh_dirty(n);
                }
            }
        }
        self.unload_with(&[pos], false, &mut out);
        self.lighting.remove(&pos);
        self.diag.remove(pos);
        self.revoked.extend(out.removed);
    }

    /// 撤销全部已加载的区块，用于重生、传送和换维度。效果和逐个 [`Self::revoke`] 一样，还没到的区块的旧标记也一并清掉，
    /// 但各张表整张清空，也不给马上要撤的邻块排队。视距 32 有四万多块，逐个撤会让画面停 0.1 秒。
    pub fn revoke_all(&mut self) {
        let all: Vec<ChunkPos> = self.world.loaded().collect();
        let gone = self.world.remove_chunks(&all);
        for &pos in &all {
            self.clean_cache.remove(pos);
            self.metrics.on_unloaded(pos);
            self.diag.remove(pos);
        }
        // 没有已加载的区块，就没有要算光、要建网格的，在途结果回来也不再认。
        self.latest.clear();
        self.uploads = uploads::UploadQueue::default();
        self.groups = group::Groups::default();
        self.lighting.clear();
        self.mesh_step.clear();
        self.estimated_mesh.clear();
        self.finishes.forget_all();
        self.wanting_mesh = mesh_queue::MeshQueue::new(ChunkPos::new(0, 0, 0));
        self.deferred_mesh.clear();
        self.boundary_light.clear();
        self.interactive_dirty.clear();
        self.waiting_light.forget_all();
        let live = self.live.drain().map(|p| [p.x, p.y, p.z]);
        self.revoked.extend(live);
        // 释放几万块的内存也要几毫秒，不占主线程。
        self.pool
            .submit_with(crate::pool::Priority::Normal, move || drop(gone));
    }

    /// 整个场景正在撤销，停止加载旧视野时也要逐帧交还已撤掉的网格。
    pub fn take_revoked(&mut self) -> Vec<[Coord; 3]> {
        std::mem::take(&mut self.revoked)
    }

    /// 这个流要被换走（例如玩家换了维度）时调用：取走渲染器上现有的全部网格键，由调用方交给
    /// 渲染器移除。区块保留，换回后用 [`Self::remesh_all`] 重新出网格。
    pub fn withdraw_meshes(&mut self) -> Vec<[Coord; 3]> {
        self.latest.clear();
        self.uploads = uploads::UploadQueue::default();
        self.groups = group::Groups::default();
        self.wanting_mesh.release();
        self.live.drain().map(|p| [p.x, p.y, p.z]).collect()
    }

    /// 这个流被换回来时调用：已加载的区块全部重新排队网格化，渲染器上才会重新有它们。
    pub fn remesh_all(&mut self) {
        let all: Vec<ChunkPos> = self.world.loaded().collect();
        self.wanting_mesh.extend(all);
    }

    /// 画法从高度 `y` 往上变了（如指挥视角分层切开）：够得着这个高度的已加载区块马上重建网格。
    ///
    /// 按玩家直接操作处理：不等周围光照算完，也不受后台网格化并发上限限制。
    /// 区块的网格会看上下相邻一格，所以往下多带一个区块。
    pub fn redraw_from(&mut self, y: i32) {
        let size = mw_world::CHUNK_SIZE;
        let hit: Vec<ChunkPos> = self
            .world
            .loaded()
            .filter(|c| (c.y + 2) * coord(size) > coord(y))
            .collect();
        self.interactive_dirty.extend(hit.iter().copied());
        self.wanting_mesh.extend(hit);
    }

    pub(super) fn center_block(&self) -> BlockPos {
        self.center.origin()
    }

    /// 位于加载范围内。`slack` 为卸载滞后量，加载范围本身为 0。
    pub(super) fn within(&self, p: ChunkPos, slack: i32) -> bool {
        self.within_view(p, slack) || self.watched(p, slack) || self.is_ticketed(p)
    }

    pub(super) fn desired(&self, p: ChunkPos) -> bool {
        self.within(p, self.loader.hysteresis)
    }

    /// 26 个邻居都已加载，或不会再被加载时，才算齐全。环境遮蔽和顶点光照会采样到
    /// 棱角相邻的区块，等齐了再算光照和网格，避免同一区块在加载期间反复重建。
    pub(super) fn neighbours_present(&self, p: ChunkPos) -> bool {
        self.source.deferred()
            || neighbours(p).all(|n| self.world.is_loaded(n) || !self.within(n, 0))
    }

    /// 邻居齐全，且周围没有未完成的光照任务时，才网格化。
    pub(super) fn ready(&self, p: ChunkPos) -> bool {
        !self.light_busy.contains(p) && self.neighbours_present(p)
    }

    /// 半径决定偏移集合，前瞻点只影响顺序。平移中心由 update 单独重置游标。
    pub(super) fn refresh_load_offsets(&mut self) {
        let radii = (self.cfg.radius_h, self.cfg.radius_v);
        if self.offsets_radii != radii {
            self.offset_cache = motion::OffsetCache::default();
            self.offsets_radii = radii;
            self.load_offsets = ChunkLoader::sorted_offsets(radii.0, radii.1);
            #[cfg(test)]
            {
                self.geometry_builds += 1;
            }
        } else if self.offsets_lead == self.lead {
            return;
        }
        self.offset_cache
            .order(&mut self.load_offsets, radii, self.lead);
        self.offsets_lead = self.lead;
        self.load_cursor = 0;
    }

    /// 生成任务的在途上限。
    pub(super) fn max_generating(&self) -> usize {
        let (threads, base) = (self.cfg.threads, self.cfg.max_generating);
        // 区块要等宿主送来时，任务只是报个坐标，耗时说明不了什么。收请求的一方自己去重、
        // 由近到远挑，这里报少了它就凑不满一批，每帧至多到这么多块，铺世界就卡在帧率上；
        // 报多了主线程每帧白跑，所以封顶。
        if self.source.deferred() {
            (base * super::depth::MOST).min(base.max(DEFERRED_MOST))
        } else {
            self.depth.limit(Kind::Generate, threads, base)
        }
    }

    /// 沿缓存的预排序偏移表推进游标并批量派发生成任务，保证玩家静止时加载不中断。
    pub(super) fn request_generation_cursor(&mut self) {
        self.refresh_load_offsets();
        self.request_watched();
        let center = self.center;
        let limit = self.max_generating();
        let mut batch = Vec::new();
        if self.load_cursor == 0 && self.generating.len() < limit {
            self.load_cursor = self.covered_prefix();
        }
        while self.generating.len() < limit && self.load_cursor < self.load_offsets.len() {
            let [dx, dy, dz] = self.load_offsets[self.load_cursor];
            self.load_cursor += 1;
            let pos = center.offset([dx, dy, dz]);
            if let Some(job) = self.prepare_chunk_job(pos) {
                batch.push(job);
            }
        }
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Normal, batch);
        self.request_ticketed();
    }

    /// 派发一个区块的生成任务；已加载或在生成中的跳过。
    pub(super) fn request_chunk(&mut self, pos: ChunkPos) {
        if let Some(job) = self.prepare_chunk_job(pos) {
            self.pool.submit_with(crate::pool::Priority::Normal, job);
        }
    }

    fn prepare_chunk_job(&mut self, pos: ChunkPos) -> Option<crate::pool::Job> {
        if self.world.is_loaded(pos) || !self.generating.insert(pos) {
            return None;
        }
        self.metrics.on_requested(pos);
        if self.source.deferred() {
            self.diag.mark(pos, StreamChunkStage::Requested);
            // 只是报个坐标，当场做完比派给工作线程便宜得多；之后收结果时再销账。
            let chunk = self.source.try_generate(pos);
            let _ = self.tx.send(Msg::Generated(pos, chunk));
            return None;
        }
        self.diag.mark(pos, StreamChunkStage::Generating);
        if let Some(chunk) = self.clean_cache.take(pos) {
            self.arrived.push_back((pos, chunk));
            return None;
        }
        let (source, tx, ns) = (
            Arc::clone(&self.source),
            self.tx.clone(),
            Arc::clone(&self.worker_ns),
        );
        Some(Box::new(move || {
            mw_trace::zone!("区块.生成");
            let t = Instant::now();
            let chunk = source.try_generate(pos);
            track(&ns, 0, t);
            let _ = tx.send(Msg::Generated(pos, chunk));
        }))
    }

    pub(super) fn insert_arrived(&mut self) {
        let time = Budget::new(self.depth.time_per_frame(INSERT_BUDGET));
        for n in 0..self.depth.per_frame(self.cfg.max_inserts) {
            if n > 0 && time.spent() {
                break;
            }
            let Some((pos, chunk)) = self.arrived.pop_front() else {
                break;
            };
            self.generating.remove(&pos);
            // 玩家已经走远的区块直接丢弃，下次靠近时再生成。
            if self.desired(pos) && !self.world.is_loaded(pos) {
                self.world.insert_chunk(pos, chunk);
                self.metrics.on_loaded(pos);
                self.diag.mark(pos, StreamChunkStage::WaitLight);
            } else if !self.world.is_loaded(pos) {
                self.diag.remove(pos);
            }
        }
    }
}

/// 区块周围 26 个相邻区块。
pub(super) fn neighbours(p: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (-1..=1).flat_map(move |dy| {
        (-1..=1).flat_map(move |dz| {
            (-1..=1)
                .filter(move |dx| (*dx, dy, dz) != (0, 0, 0))
                .map(move |dx| ChunkPos::new(p.x + dx, p.y + dy, p.z + dz))
        })
    })
}

pub(super) fn track(ns: &[AtomicU64; 6], kind: usize, since: Instant) {
    ns[kind].fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed);
    ns[kind + 3].fetch_add(1, Ordering::Relaxed);
}
