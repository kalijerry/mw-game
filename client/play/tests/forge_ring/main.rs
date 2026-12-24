#![cfg(feature = "factory")]
//! 从加载范围外看熔星炉。其余行走、起跳、重开和收环的用例在
//! `client/glue/tests/hosted/vehicles/forge_ring.rs`；这一项留在这里，是因为进程内服务
//! 只下发视距内的环和炉，走远就整座不画了。
mod afar;

use glam::Vec3;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Coord};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::path::Path;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 60.0;
/// 控制器。炉心在它北边 50 格，平台底面贴着地面。
const AT: BlockPos = BlockPos::new(8, FLAT_SURFACE as Coord + 2, 58);

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 13,
        threads: 4,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        5,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )
    .unwrap()
}

/// 一直推进到 `done`，最多等两分钟。
fn wait(game: &mut VoxelGame, what: &str, mut done: impl FnMut(&mut VoxelGame) -> bool) {
    let end = Instant::now() + Duration::from_secs(300);
    while !done(game) {
        assert!(Instant::now() < end, "等不到：{what}");
        game.frame(&FrameInput::default(), DT);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_whole_forge_is_still_drawn_from_beyond_the_loaded_range() {
    let dir = std::env::temp_dir().join(format!("mw-forge-ring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = open(&dir);
    let far = [-90, 90].map(|d| BlockPos::new(AT.x + d, AT.y + 190, AT.z - 50));
    wait(&mut game, "周围区块", |g| {
        far.iter().chain([&AT]).all(|&p| g.block(p).is_some())
    });
    let controller = game.registry().lookup("base:star_forge_core_controller");
    game.set_block(AT, controller.unwrap()).unwrap();
    game.frame(&FrameInput::default(), DT);
    assert!(game.megabuild_start(AT) > 100_000);
    assert!(game.ring_landing().is_none(), "没成形不该有环");
    wait(&mut game, "搭完", |g| {
        g.megabuild_tick();
        g.megabuild_remaining() == 0
    });
    wait(&mut game, "成形后出现环", |g| {
        g.ring_landing().is_some()
    });

    // 站到平台上存档，重开后走远了看。
    let ground = AT.y as f32;
    game.teleport(Vec3::new(AT.x as f32 - 4.0, ground, AT.z as f32 - 13.5));
    wait(&mut game, "站稳", |g| {
        !g.teleporting() && g.player().body.on_ground
    });
    game.save().unwrap();
    drop(game);
    let mut game = open(&dir);
    wait(&mut game, "重开后载入", |g| {
        g.block(AT).is_some() && g.ring_landing().is_some()
    });
    afar::whole(&mut game);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
