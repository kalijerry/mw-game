//! 旧单机测试共用的取景、走帧和抽水机位置。
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
#[cfg(feature = "factory")]
use mw_world::{BlockPos, Coord};

pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

pub fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 抽水机的位置：出生点旁边一格。
pub fn pump_pos(g: &VoxelGame) -> BlockPos {
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as Coord + 1,
        f.y.floor() as Coord + 1,
        f.z.floor() as Coord,
    )
}
