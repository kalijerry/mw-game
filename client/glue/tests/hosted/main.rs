//! 在进程内服务上跑的玩法测试，逐拍推进（#3351）。旧单机的测试按主题搬到这里，
//! 一个主题一个模块。台架见 `mw_net_glue::Stepper`。
mod buckets;
mod build_area;
mod build_flat;
mod build_sculpt;
mod build_village;
mod crafter;
mod determinism;
mod doors;
mod furnaces;
mod hoppers;
mod kit;
mod life_campfire;
mod life_death;
mod life_environment;
mod life_farm;
mod life_fluids;
mod life_leaves;
mod life_sleep;
mod loose;
mod mining_actions;
mod mining_blocks;
mod mining_ground;
mod mining_items;
mod mining_look;
mod mining_pick;
mod mining_pick_rules;
mod mining_spawn;
mod mining_utility;
mod misc_blast;
mod misc_blast_big;
mod misc_blast_kit;
mod misc_cutaway;
mod misc_flat;
mod misc_look;
mod misc_models;
mod misc_submerged;
mod misc_vacuum;
mod misc_window_kit;
mod offhand;
mod reopen_drops;
mod stations;
mod survival;
mod throws;
mod tools;
mod torches;

use mw_net_glue::{window_cmd, Stepper};
use mw_play::{Action, Mode};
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

/// 发一次丢出，返回服务端认不认。
fn throw(b: &mut Stepper, from: u8, count: u32) -> Result<(), String> {
    let aim = b.game.throw_aim();
    let cmd = window_cmd(Action::Throw { from, count, aim }, aim).unwrap();
    let key = b.net.command(cmd).unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&key).expect("有结论")
}

/// 在脚边放一格双份木半砖：先放单层，再往上合一块（`/setblock` 不认状态变体名）。
fn double_slab(b: &mut Stepper, rel: [i32; 3]) {
    b.set(rel, "base:plank_slab").unwrap();
    b.hold("plank_slab", 1).unwrap();
    let [x, y, z] = rel.map(|v| v as f32);
    b.aim([x + 0.5, y + 0.5, z + 0.5]);
    b.click().unwrap();
    let at = b.at(rel[0], rel[1], rel[2]);
    let full = b.block_id("base:plank_slab:double");
    b.until("合成双份", |b| {
        b.game.block(at) == Some(full) && b.count("plank_slab") == 0
    })
    .unwrap();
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
