//! 单机停留留存接线：复用 `mw_world::DwellTracker`，按整数游戏时间毫秒推进。
//!
//! 留存区块仅调用 [`mw_world::World::mark_modified`] 纳入待落盘集合，
//! 不触发网格重建、光照重算或方块变更事件；未达阈值计时表仅存会话内存。

use crate::game::VoxelGame;
use mw_world::{BlockPos, ChunkPos, Coord};

impl VoxelGame {
    /// 当前会话的停留留存阈值（毫秒）。`0` 表示禁用。
    pub fn dwell_retain_ms(&self) -> u64 {
        self.dwell.threshold_ms()
    }

    /// 推进单机停留留存计时（仅接受整数游戏时间增量，暂停时 `dt_ms == 0` 不累计）。
    pub(crate) fn step_dwell(&mut self, dt_ms: u64) {
        if dt_ms == 0 || self.dwell.threshold_ms() == 0 {
            return;
        }
        let pos = self.player.body.pos;
        if !pos.is_finite() {
            return;
        }
        let center = BlockPos::new(
            pos.x.floor() as Coord,
            pos.y.floor() as Coord,
            pos.z.floor() as Coord,
        )
        .chunk();
        let dim = self.dims.active().as_str();
        let newly: Vec<ChunkPos> = {
            let world = self.dim.streamer.world();
            self.dwell
                .advance_loaded(dim, &[center], dt_ms, |p| world.is_loaded(p))
        };
        if newly.is_empty() {
            return;
        }
        let world = self.dim.streamer.world_mut();
        for chunk in newly {
            world.mark_modified(chunk);
        }
    }
}
