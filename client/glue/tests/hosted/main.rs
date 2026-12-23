//! 在进程内服务上跑的玩法测试，逐拍推进（#3351）。旧单机的测试按主题搬到这里，
//! 一个主题一个模块。台架见 `mw_net_glue::Stepper`。
mod autosave_failure;
mod beds;
mod broken_saves;
mod buckets;
mod chest_sync;
mod chests;
mod crafter;
mod determinism;
mod doors;
mod forceload;
mod furnaces;
mod hopper_placed;
mod hoppers;
mod hunger;
mod kit;
mod kits;
mod loose_sand;
mod new_world_dir;
mod offhand;
mod reopen;
mod stations;
mod survival;
mod swapped_containers;
mod throws;
mod tools;
mod torches;
mod vitals;
mod world_edge;
mod worn_reload;

use mw_net_glue::Stepper;
use mw_play::Mode;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};

/// 一个刚建好、用完即删的世界。`台架` 先于目录丢弃。
struct World {
    bench: Stepper,
    dir: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

/// 按种子建世界，脚边铺好石台，人落稳。
fn world(seed: i64) -> World {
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
fn view() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    }
}

/// 脚所在的格。
fn feet(b: &Stepper) -> BlockPos {
    let p = b.game.player().body.pos;
    let [x, y, z] = p.to_array().map(|v| v.floor() as Coord);
    BlockPos::new(x, y, z)
}

/// 右键一次，等服务端认账、`near` 一带的方块到手。
fn right_click(b: &mut Stepper, near: BlockPos) {
    b.click().unwrap();
    b.beats(2).unwrap();
    b.sync(near).unwrap();
}

/// 低头看正脚下。
fn look_down(b: &mut Stepper) {
    b.frame(FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..Default::default()
    });
}

/// 切到创造模式，服务端和客户端一起换。
fn creative(b: &mut Stepper) {
    b.command("/gamemode creative".into(), |_| true).unwrap();
    b.mode = Mode::Creative;
    b.beats(5).unwrap();
}
