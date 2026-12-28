//! `MW_FILM=目录`：让世界走拍，连着拍一段短片，每帧一张图。
//!
//! 每帧世界走 0.1 秒（两拍），画面时钟跟着走同样多，和软件渲染一张花多久无关。
//! `MW_FRAMES` 是张数，默认 60。用 `ffmpeg -framerate 10 -i 目录/f%04d.png` 合成。

use super::{stage::Stage, upload_idle};
use mw_graphics::Renderer;
use mw_player::FrameInput;
use std::{env, path::Path};

const FRAME_MS: u64 = 100;
/// 世界一拍是 50 毫秒。
const BEAT: f32 = 0.05;

pub(super) fn run(
    stage: &mut Stage,
    gpu: &mut Renderer,
    time: f32,
    dir: &Path,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let frames: u64 = env::var("MW_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    for i in 0..frames {
        stage.world.game.hold_picture_clock(1 + i * FRAME_MS);
        for _ in 0..FRAME_MS / 50 {
            let out = stage.world.live_frame(&FrameInput::default(), BEAT)?;
            upload_idle(&mut stage.world.game, gpu, out);
        }
        stage.capture(gpu, time, &dir.join(format!("f{i:04}.png")))?;
    }
    Ok(())
}
