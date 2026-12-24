//! 从 `admin` 拆出：`set_speed_scale`、`speed_scale`、`blocked` 等。

use super::*;

impl VoxelGame {
    /// 移动速度倍率，1 为默认。
    pub fn set_speed_scale(&mut self, k: f32) {
        self.player.cfg.speed_scale = k;
    }

    pub fn speed_scale(&self) -> f32 {
        self.player.cfg.speed_scale
    }
}
