//! 额外维度里的落点搜索入口：玩家先停在起始高度。逐帧找地面的本地推进已随旧单机删除。

use crate::game::VoxelGame;
use glam::Vec3;

/// 起始探测高度：海平面附近。
const START_Y: i32 = 62;
/// 进行中的落点搜索（只表示正在找落点）。
#[derive(Clone, Debug)]
pub(crate) struct Search;

impl VoxelGame {
    /// 开始搜索：玩家先停在起点列的起始高度。
    pub(crate) fn begin_landing(&mut self) {
        self.dims.travel.search = Some(Search);
        self.player.teleport(Vec3::new(0.5, START_Y as f32, 0.5));
    }
}
