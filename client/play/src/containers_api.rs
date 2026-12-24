//! 游戏会话对外的储罐入口（工厂玩法包）。箱子入口见 `chests_api`。

use crate::game::VoxelGame;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_world::BlockPos;

impl VoxelGame {
    /// 这一格储罐的共享存储；方块不是储罐或工厂未启用时为 `None`。
    pub fn tank_at(&mut self, pos: BlockPos) -> Option<Shared<Tank>> {
        if !self.allowed(pos) {
            return None;
        }
        self.dim
            .simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)?
            .factory
            .as_mut()?
            .tanks
            .tank_at(self.dim.streamer.world(), pos)
    }
}
