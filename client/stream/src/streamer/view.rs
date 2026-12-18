//! 运行中调整视距和细节距离。

use super::*;

impl ChunkStreamer {
    /// 运行中改视距和细节距离：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    /// 创建时没有开粗网格的流式加载保持关闭。
    pub fn set_view(&mut self, radius_h: i32, detail: i32) {
        let radius_h = radius_h.max(2);
        self.cfg.radius_h = radius_h;
        self.cfg.lod = if self.lod_enabled {
            crate::lod::rings_for(radius_h, detail)
        } else {
            Vec::new()
        };
        self.loader.radius_h = radius_h;
        self.tiered_at = ChunkPos::new(i32::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(i32::MIN, 0, 0);
    }

    /// 当前水平加载半径（区块）。
    pub fn view_radius(&self) -> i32 {
        self.cfg.radius_h
    }
}
