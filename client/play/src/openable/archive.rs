//! 遗迹档案柜与遗迹罗盘在单机里的接线。挑矿床与方位的规则在 `mw-ruins`。
//!
//! 联机局本机没有世界种子，这里不处理，由服务端读给本人（`network` 的 `ruin_sense`）。

use crate::game::VoxelGame;
use mw_world::Coord;

impl VoxelGame {
    /// 取走本帧从档案柜里读到的地图标记：（名称，位置）。
    pub fn take_archive_marks(&mut self) -> Vec<(String, [Coord; 3])> {
        std::mem::take(&mut self.utility.archive_marks)
    }
}

impl VoxelGame {}

impl VoxelGame {}
