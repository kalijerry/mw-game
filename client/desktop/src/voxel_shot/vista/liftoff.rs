//! `MW_LIFTOFF=秒数`：拍之前先让世界运转到有火箭离台升空了这么久。

use crate::voxel_view as view;
use mw_graphics::Renderer;
use mw_play::{RocketAct, RocketMark, VoxelGame};
use mw_player::FrameInput;

/// 最多运转这么多帧，每秒六十帧，合五分钟。
const FRAMES: u32 = 18_000;

/// 没写 `MW_LIFTOFF` 就不等。
pub(super) fn wait(game: &mut VoxelGame, gpu: &mut Renderer) {
    let after = std::env::var("MW_LIFTOFF").ok();
    let Some(after) = after.and_then(|v| v.parse::<f32>().ok()) else {
        return;
    };
    let up = |r: &RocketMark| r.act == RocketAct::Climb && r.gone_ms as f32 >= after * 1000.;
    for _ in 0..FRAMES {
        if game.rockets().iter().any(up) {
            break;
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, game, &mut out);
    }
}
