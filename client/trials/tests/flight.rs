//! 试玩场景里的飞机：新手只按前进和抬头也要能飞起来。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;

fn find_core(game: &VoxelGame, x: i32, z: i32) -> Option<BlockPos> {
    let ground = FLAT_SURFACE as i32;
    let cells = (-12..=12).flat_map(|dx| (-12..=12).map(move |dz| (dx, dz)));
    cells
        .flat_map(|(dx, dz)| (0..12).map(move |y| BlockPos::new(x + dx, ground + y, z + dz)))
        .find(|&p| {
            let def = game.block(p).and_then(|b| game.registry().def(b));
            def.is_some_and(|d| d.name.starts_with("base:vehicle_core"))
        })
}

#[test]
fn dbg_flight() {
    let dir = std::env::temp_dir().join(format!("mw-flight-{}", std::process::id()));
    mw_trials::build("vehicles", &dir).unwrap();
    for (wait, hold) in [(0u32, 60u32), (3, 60), (5, 60), (8, 60), (99, 0), (5, 3)] {
        let copy = dir.with_extension("run");
        let _ = std::fs::remove_dir_all(&copy);
        std::process::Command::new("cp")
            .arg("-r")
            .arg(&dir)
            .arg(&copy)
            .status()
            .unwrap();
        let cfg = StreamConfig {
            radius_h: 6,
            radius_v: 2,
            threads: 4,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open_with(&Models::default(), Some(copy), 1, cfg).unwrap();
        mw_showcase::ctx::goto(&mut game, BlockPos::new(24, FLAT_SURFACE as i32 + 4, -18)).unwrap();
        for _ in 0..200 {
            game.frame(&FrameInput::default(), 1.0 / 60.0);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let core = find_core(&game, 24, -18).expect("core");
        let key = game.launch_vehicle(core).unwrap();
        println!("== wait {wait}s hold {hold}s driving {:?}", game.driving());
        let start = game.vehicle_pose(key).unwrap();
        let mut last = start;
        for f in 0..(60 * 25u32) {
            let mut i = FrameInput::default();
            i.movement.forward = 1.0;
            i.movement.jump = f >= wait * 60 && f < (wait + hold) * 60;
            game.frame(&i, 1.0 / 60.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
            if f % 60 == 59 {
                let Some(p) = game.vehicle_pose(key) else {
                    println!("gone");
                    break;
                };
                let d = |a: [f64; 3], b: [f64; 3]| {
                    (
                        ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt(),
                        a[1] - b[1],
                    )
                };
                let (run, up) = d(p.at, start.at);
                let (v, _) = d(p.at, last.at);
                println!(
                    "{}s 速度{v:.1} 距离{run:.0} 高{up:.1} 坐着{}",
                    f / 60 + 1,
                    game.driving().is_some()
                );
                last = p;
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
