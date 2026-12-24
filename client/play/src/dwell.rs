//! 停留留存阈值的读取入口。旧单机的推进计时已删除；远程局的计时表阈值为 0，不会推进。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 当前会话的停留留存阈值（毫秒）。`0` 表示禁用。
    pub fn dwell_retain_ms(&self) -> u64 {
        self.dwell.threshold_ms()
    }
}
