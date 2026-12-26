//! 分帧卸载远区块。留在队列里的区块仍由世界持有，可以继续编辑。

use super::{ChunkStreamer, StreamUpdate};
use mw_world::ChunkPos;

#[cfg(test)]
mod tests;

/// 32 区块视距直行一次约移出 800 块。每帧交还一段，连续赶路时也限制额外驻留量。
const PER_FRAME: usize = 96;
const MAX_PENDING: usize = 8 * PER_FRAME;
/// 宿主换载时一帧能送来几百个区块，旧区块也要跟得上。小步移动仍用较小的批次。
const RELOCATE_BATCH: usize = 512;

impl ChunkStreamer {
    /// 新计划已包含仍在视距外的旧队尾。折返或保留范围变化后，不再照旧计划移出。
    pub(super) fn start_unload(&mut self, mut list: Vec<ChunkPos>, step: bool) -> Vec<ChunkPos> {
        // 连续跨列或折返时也要结清上一次的边界。
        self.release_boundary();
        self.pending_unload.clear();
        let mut first = list.len();
        if step {
            first = first.min(PER_FRAME.max(first.saturating_sub(MAX_PENDING)));
        }
        if self.source.deferred() {
            first = first.min(RELOCATE_BATCH);
        }
        if first < list.len() {
            self.pending_unload.extend(list.drain(first..));
        }
        list
    }

    /// 撤销即时生效，已经不在世界里的区块不能再次清理网格和诊断状态。
    pub(super) fn resume_unload(&mut self) -> Vec<ChunkPos> {
        if self.pending_unload.is_empty() {
            return Vec::new();
        }
        let limit = if self.pending_unload.len() > MAX_PENDING {
            RELOCATE_BATCH
        } else {
            PER_FRAME
        };
        let count = self.pending_unload.len().min(limit);
        let mut list: Vec<_> = self.pending_unload.drain(..count).collect();
        list.retain(|&p| self.world.is_loaded(p) && !self.desired(p));
        list
    }

    pub(super) fn unload_slice(&mut self, list: &[ChunkPos], out: &mut StreamUpdate) {
        if !list.is_empty() {
            // 先收走玩家编辑等已有任务。移出后新增的补光恰好覆盖仍在场的面邻块。
            self.waiting_light.extend(self.world.take_light_dirty());
            self.unload(list, out);
            self.boundary_light.extend(self.world.take_light_dirty());
        }
        if self.pending_unload.is_empty() {
            self.release_boundary();
        }
    }

    /// 折返或改视距时只补回重新可见的任务，仍在远处的等实际卸载时清理。
    pub(super) fn resume_visible_meshes(&mut self) {
        if self.deferred_mesh.is_empty() {
            return;
        }
        let mut deferred = std::mem::take(&mut self.deferred_mesh);
        deferred.retain(|&pos| {
            if self.needs_mesh(pos) {
                self.wanting_mesh.insert(pos);
                return false;
            }
            true
        });
        self.deferred_mesh = deferred;
    }

    fn release_boundary(&mut self) {
        for pos in self.boundary_light.drain() {
            let Some(chunk) = self.world.chunk(pos) else {
                continue;
            };
            self.waiting_light.insert(pos);
            // 实心块的亮度可能完全不变，但原来被邻块遮住的面已经露出来了。
            // 等整批卸载后再入队，由常规队列去重并处理视距外的加载票。
            if !chunk.is_empty() {
                self.wanting_mesh.insert(pos);
            }
        }
    }
}
