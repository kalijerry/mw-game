//! 水平跨一列时分帧卸载远区块。留在队列里的区块仍由世界持有，可以继续编辑。

use super::{ChunkStreamer, StreamUpdate};
use mw_world::ChunkPos;

#[cfg(test)]
mod tests;

/// 32 区块视距直行一次约移出 800 块。每帧交还一段，连续赶路时也限制额外驻留量。
const PER_FRAME: usize = 96;
const MAX_PENDING: usize = 8 * PER_FRAME;

impl ChunkStreamer {
    /// 新计划已包含仍在视距外的旧队尾。折返或保留范围变化后，不再照旧计划移出。
    pub(super) fn start_unload(&mut self, mut list: Vec<ChunkPos>, step: bool) -> Vec<ChunkPos> {
        // 连续跨列也要结清上一次的边界，不能把补光无限推迟。
        self.release_boundary_light();
        self.pending_unload.clear();
        if step && list.len() > PER_FRAME {
            let first = PER_FRAME.max(list.len().saturating_sub(MAX_PENDING));
            self.pending_unload.extend(list.drain(first..));
        }
        list
    }

    /// 撤销即时生效，已经不在世界里的区块不能再次清理网格和诊断状态。
    pub(super) fn resume_unload(&mut self) -> Vec<ChunkPos> {
        if self.pending_unload.is_empty() {
            return Vec::new();
        }
        let count = self.pending_unload.len().min(PER_FRAME);
        let mut list: Vec<_> = self.pending_unload.drain(..count).collect();
        list.retain(|&p| self.world.is_loaded(p) && !self.desired(p));
        list
    }

    pub(super) fn unload_slice(&mut self, list: &[ChunkPos], out: &mut StreamUpdate) {
        if self.pending_unload.is_empty() {
            self.release_boundary_light();
            if !list.is_empty() {
                self.unload(list, out);
            }
            return;
        }
        // 先取走此前的脏块，玩家编辑等原有任务照常推进。只有这次移出区块
        // 新产生的补光需要等，避免给下一批就要移走的邻块计算光照和网格。
        self.waiting_light.extend(self.world.take_light_dirty());
        self.unload(list, out);
        self.boundary_light.extend(self.world.take_light_dirty());
    }

    fn release_boundary_light(&mut self) {
        if !self.boundary_light.is_empty() {
            let world = &self.world;
            self.waiting_light.extend(
                self.boundary_light
                    .drain(..)
                    .filter(|&p| world.is_loaded(p)),
            );
        }
    }
}
