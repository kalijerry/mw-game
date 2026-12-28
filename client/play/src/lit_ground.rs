//! 光照叠加要标的地面：脚下附近、能站东西、方块光落在给定范围里的空格。只读。

use crate::game::VoxelGame;
use mw_player::CellVec;

impl VoxelGame {
    /// `feet` 附近方块光在 `min..=max` 的可站立空格：下面是不透明实心块，
    /// 自己和头顶都不是实心块，自己不是液体。没载入的格子跳过。
    pub fn lit_ground(&self, feet: CellVec, min: u8, max: u8) -> Vec<CellVec> {
        self.world_view().lit_ground(feet, min, max)
    }
}
