//! 从 `chunk_store` 拆出：`has_chunks`、`arena_stats`、`page_use` 等。

use super::*;

/// 基于哈希集合的 O(1) 可见/已绘判定，供 `all_drawn_or_culled` 与单元测试复用。
pub(in super::super) fn all_drawn_or_culled_in(
    drawn: &HashSet<[i64; 3]>,
    targets: &[[i64; 3]],
    frustum: &Frustum,
) -> bool {
    targets.iter().all(|key| {
        let o = key.map(|v| (v as f64 * 16.) as f32);
        !frustum.intersects_aabb(o, o.map(|v| v + 16.)) || drawn.contains(key)
    })
}

impl VoxelRenderer {
    /// 正在显示体素世界。飞得很高时周围一块网格也没有，天空仍归这里画。
    pub fn has_chunks(&self) -> bool {
        let still = self.chunks.is_empty() && self.spaces.all.is_empty();
        let moving = self.dynamic.has_draw() || self.creatures.has_draw() || self.parts.draws() > 0;
        !still || self.sky_override.is_some() || moving
    }

    /// Arena pages and vertices in use, for diagnostics.
    pub fn arena_stats(&self) -> (usize, u32) {
        (
            self.arena.pages() + self.translucent_arena.pages(),
            self.arena.used() + self.translucent_arena.used(),
        )
    }

    /// 不透明和半透明区块网格页各自的占用。
    pub fn page_use(&self) -> [crate::PageUse; 2] {
        [self.arena.usage(), self.translucent_arena.usage()]
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 已上传到 GPU 的地形区块数。
    pub fn uploaded_chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 指定区块坐标是否已上传地形网格。
    pub fn has_uploaded_chunk(&self, key: [i64; 3]) -> bool {
        self.origin
            .try_chunk(key)
            .is_some_and(|local| self.chunks.get(&local).is_some())
    }

    /// 返回上一帧的体素渲染统计结果（`draw` 尚未执行时读到的是上一帧数据），并刷新当前实时 `Arena` 页数与占用。
    pub fn voxel_stats(&self) -> VoxelStats {
        let (pages, vertices) = self.arena_stats();
        self.last_stats.with_arena(pages, vertices)
    }

    /// 上一次 `prepare` 的剔除、排序、批计划、写缓冲耗时。
    pub fn prepare_times(&self) -> [std::time::Duration; 4] {
        self.prepare_times
    }

    pub(crate) fn submitted_terrain(&self) -> impl Iterator<Item = [i64; 3]> + '_ {
        let keys = self.chunks.keys();
        self.selection
            .slots()
            .filter_map(|slot| keys.get(slot as usize).copied())
            .map(|key| self.origin.world_chunk(key))
    }

    /// 检查给定目标区块集合是否均已进入本次绘制队列，或位于视锥之外（可剔除）。
    /// 每次现建集合，供基准核对用；在 `draw` 之后、下一次增删区块之前调用。
    pub fn all_drawn_or_culled(&self, targets: &[[i64; 3]], frustum: &Frustum) -> bool {
        let drawn = self.submitted_terrain().collect();
        all_drawn_or_culled_in(&drawn, targets, frustum)
    }
}
