//! 右键砂床和青铜钟：砂床登记一次开窗请求，钟敲一下。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 这一局敲过几次钟，以及最近敲的那口的位置。
    pub fn bell_rung(&self) -> (u32, [f64; 3]) {
        self.utility.rung
    }
}
