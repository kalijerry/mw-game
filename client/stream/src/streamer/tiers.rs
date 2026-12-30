//! 视距与粗细层级：运行中改范围，玩家走动时换步长，细区块与粗区块的接缝。

use super::jobs::neighbours;
use super::*;
use crate::lod::step_for;

#[cfg(test)]
mod tests;

impl ChunkStreamer {
    /// 运行中改视距和细节距离：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    /// 创建时没有开粗网格的流式加载保持关闭。
    pub fn set_view(&mut self, radius_h: i32, detail: i32) {
        self.configure_view(radius_h, detail, self.initially_tiered);
    }

    /// 玩家调整视距时按当前设置重新分环，即使开局时细节距离覆盖了整个视距。
    pub fn set_player_view(&mut self, radius_h: i32, detail: i32) {
        self.configure_view(radius_h, detail, true);
    }

    fn configure_view(&mut self, radius_h: i32, detail: i32, tiered: bool) {
        let radius_h = radius_h.max(2);
        let lod = if tiered {
            crate::lod::view_rings(radius_h, detail, self.cfg.early_far_lod)
        } else {
            Vec::new()
        };
        if self.cfg.lod != lod {
            self.cfg.lod = lod;
            self.lod_changed = true;
        }
        if self.cfg.radius_h == radius_h {
            return;
        }
        self.cfg.radius_h = radius_h;
        self.loader.radius_h = radius_h;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 运行中改竖直半径，下一次 `update` 起生效。
    pub fn set_vertical(&mut self, radius_v: i32) {
        let radius_v = radius_v.max(1);
        self.cfg.radius_v = radius_v;
        self.loader.radius_v = radius_v;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 玩家换了区块或调整了分环后，步长变了的区块重新网格化。
    pub(super) fn retier(&mut self) {
        let changed = std::mem::take(&mut self.lod_changed);
        if !changed && self.center == self.tiered_at {
            return;
        }
        self.tiered_at = self.center;
        self.retier_finishes();
        if !changed && self.cfg.lod.is_empty() {
            return;
        }
        // 以实际的旧步长为准，包含观察点、保留区和滞后环中的细网格。
        // 任意细网格的 26 邻块，水平两轴距中心都不会超过最远细块再加一。
        let center = self.center;
        let reach = |p: ChunkPos| p.x.abs_diff(center.x).max(p.z.abs_diff(center.z));
        let mut fine_reach = 0;
        let stale: Vec<(ChunkPos, i32)> = self
            .mesh_step
            .iter()
            .filter_map(|(&p, &old)| {
                if old == 1 {
                    fine_reach = fine_reach.max(reach(p).saturating_add(1));
                }
                let new = step_for(&self.cfg.lod, self.detail_center(p), p, old);
                (new != old).then_some((p, new))
            })
            .collect();
        // 先找出贴着变更区的细邻块，边界面要跟着变。刚从粗变细的已经在 stale 里。
        let fine_next_to = stale
            .iter()
            .filter(|(p, _)| reach(*p) <= fine_reach)
            .flat_map(|(p, _)| neighbours(*p))
            .filter(|n| self.mesh_step.get(n).copied() == Some(1));
        for pos in stale.iter().map(|(p, _)| *p).chain(fine_next_to) {
            // 改设置时丢弃在途的旧步长和旧接缝。成批改动仍要整批换上，之后再补。
            if changed
                && (self.meshing > 0 || self.uploads.contains(pos))
                && self.latest.get(&pos) != self.groups.requested(&pos)
            {
                self.latest.remove(&pos);
                if self.uploads.remove(pos) {
                    self.diag.mark(pos, StreamChunkStage::WaitMesh);
                }
            }
            self.wanting_mesh.insert(pos);
        }
        // 任务派发前记全新步长，先重建的近处区块也要看到远处邻居将变成什么样。
        self.mesh_step.extend(stale);
    }

    /// `pos` 该用的合并步长，区块每次换步长都先记进 `mesh_step`。
    pub(super) fn step_at(&self, pos: ChunkPos) -> i32 {
        let current = self.mesh_step.get(&pos).copied().unwrap_or(1);
        step_for(&self.cfg.lod, self.detail_center(pos), pos, current)
    }

    /// 邻接的区块里用粗网格的那些。还没建网格的按它将用的算，并且记下来：
    /// 玩家在它建好之前走开，步长变了，[`Self::retier`] 才知道这里也要跟着重建。
    /// 空区块没有网格，不算。
    pub(super) fn coarse_around(&mut self, pos: ChunkPos) -> HashSet<ChunkPos> {
        let solid = |p: &ChunkPos| self.world.chunk(*p).is_some_and(|c| !c.is_empty());
        let steps: Vec<_> = neighbours(pos)
            .filter(solid)
            .map(|p| (p, self.step_at(p)))
            .collect();
        self.mesh_step.extend(steps.iter().copied());
        steps
            .into_iter()
            .filter(|(_, step)| *step > 1)
            .map(|(p, _)| p)
            .collect()
    }
}
