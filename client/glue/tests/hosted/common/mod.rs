//! 各组共用的台架帮手。在用例里写 `use crate::{world, World};`。
pub(crate) mod kit;

use mw_net_glue::Stepper;
use mw_play::Mode;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};

/// 一个刚建好、用完即删的世界。`台架` 先于目录丢弃。
pub(crate) struct World {
    pub(crate) bench: Stepper,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) _tmp: tempfile::TempDir,
}

/// 按种子建世界，脚边铺好石台，人落稳。
pub(crate) fn world(seed: i64) -> World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, seed).unwrap();
    let mut bench = Stepper::open(&dir, view()).unwrap();
    bench.level().unwrap();
    bench.beats(40).unwrap();
    World {
        bench,
        dir,
        _tmp: tmp,
    }
}

/// 台架用的小视距。
pub(crate) fn view() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    }
}

/// 脚所在的格。
pub(crate) fn feet(b: &Stepper) -> BlockPos {
    let p = b.game.player().body.pos;
    let [x, y, z] = p.to_array().map(|v| v.floor() as Coord);
    BlockPos::new(x, y, z)
}

/// 右键一次，等服务端认账、`near` 一带的方块到手。
pub(crate) fn right_click(b: &mut Stepper, near: BlockPos) {
    b.click().unwrap();
    b.beats(2).unwrap();
    b.sync(near).unwrap();
}

/// 低头看正脚下。
pub(crate) fn look_down(b: &mut Stepper) {
    b.frame(FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..Default::default()
    });
}

/// 切到创造模式，服务端和客户端一起换。
pub(crate) fn creative(b: &mut Stepper) {
    b.command("/gamemode creative".into(), |_| true).unwrap();
    b.mode = Mode::Creative;
    b.beats(5).unwrap();
}
