//! 内置分层画法的附加通道一起装卸：远景（低档以上，最低档看设置）、爆炸（标准档以上）和全局光照（高档以上）。

use crate::{blast_view, far_view, global_light};
use mw_graphics::Renderer;
use mw_play::VoxelGame;

/// 换世界或重建渲染器时撤掉旧的。
pub fn reset(gpu: &mut Renderer) {
    far_view::reset(gpu);
    global_light::reset(gpu);
    blast_view::reset(gpu);
}

/// 每帧按当前档位和设置装上或撤掉。
pub fn sync(gpu: &mut Renderer, game: &VoxelGame) {
    far_view::sync(gpu, game);
    global_light::sync(gpu);
    blast_view::sync(gpu);
}

/// 加载页用：先按玩家的设置决定要不要全局光照，免得白装一遍。
pub fn preload(gpu: &mut Renderer, game: &VoxelGame, global: bool) {
    global_light::set(global && !crate::fast_raster::enabled());
    sync(gpu, game);
}

/// 离屏截图和测速用：装好，并等远景算出来。
pub fn ready(gpu: &mut Renderer, game: &VoxelGame) {
    far_view::ready(gpu, game);
    global_light::sync(gpu);
    blast_view::sync(gpu);
}
