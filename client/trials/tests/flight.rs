//! 试玩场景里的飞机：新手只按前进和抬头也要能飞起来。

use mw_net_glue::Stepper;
use mw_play::{Craft, DashHint, RemoteCmd, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 停在 `x`、`z` 的那架飞机的核心。
fn find_core(game: &VoxelGame, [x, z]: [i32; 2]) -> Option<BlockPos> {
    let cells = (-12..=12).flat_map(|dx| (-12..=12).map(move |dz| (dx, dz)));
    cells
        .flat_map(|(dx, dz)| {
            (0..12).map(move |y| {
                BlockPos::new(coord(x + dx), coord(FLAT_SURFACE as i32 + y), coord(z + dz))
            })
        })
        .find(|&p| {
            let def = game.block(p).and_then(|b| game.registry().def(b));
            def.is_some_and(|d| d.name.starts_with("base:vehicle_core"))
        })
}

#[test]
fn the_parked_plane_takes_off_with_two_keys() {
    fly("vehicles", [40, -14]);
}

/// 飞机厂跑道南头那架，和厂里下线的是同一张图纸。
#[test]
fn the_plane_at_the_works_takes_off_from_its_runway() {
    fly("air_campus", [104, 40]);
}

/// 打开场景，坐进停在 `spot` 的飞机，照仪表盘开十二秒：先只按前进，提示抬头后才抬头。
fn fly(trial: &str, spot: [i32; 2]) {
    let dir = std::env::temp_dir().join(format!("mw-flight-{trial}-{}", std::process::id()));
    mw_trials::build(trial, &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 2,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    let [x, z] = spot;
    let near = format!("/tp {x} {} {z}", FLAT_SURFACE + 4);
    b.net.server_command(near);
    b.until("飞机停在跑道上", |b| {
        find_core(&b.game, spot).is_some()
    })
    .unwrap();
    b.beats(40).unwrap();
    let core = find_core(&b.game, spot).unwrap();
    let pos = [core.x, core.y, core.z];
    let go = RemoteCmd::Vehicle { op: 0, id: 0, pos };
    let sent = b.net.command(go).unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&sent).unwrap().expect("出发");
    b.until("坐在飞机上", |b| b.game.vehicle_dash().is_some())
        .unwrap();
    let key = b.game.driving().unwrap();
    let from = b.game.vehicle_pose(key).unwrap().at;
    let mut keys = FrameInput::default();
    keys.movement.forward = 1.0;
    let mut hints = Vec::new();
    for _ in 0..20 * 12 {
        // 一路按着抬头会多吃阻力，速度刚好卡在离地速度上，所以等提示了再按。
        keys.movement.jump |= hints.contains(&DashHint::PullUp);
        b.frame(keys);
        b.net.tick().unwrap();
        // 服务端按墙钟判走得快不快，一拍要真的过这么久。
        std::thread::sleep(Duration::from_millis(50));
        let dash = b.game.vehicle_dash().expect("坐着就有仪表盘");
        assert_eq!(dash.craft, Craft::Plane);
        hints.extend(dash.hint);
    }
    let at = b.game.vehicle_pose(key).unwrap().at;
    println!(
        "十二秒升到 {:.0} 格，走了 {:.0} 格",
        at[1] - from[1],
        from[2] - at[2]
    );
    assert!(at[1] - from[1] > 10.0, "飞起来了：{from:?} {at:?}");
    assert!(from[2] - at[2] > 50.0, "机头朝北，往北飞：{from:?} {at:?}");
    let first = hints.first().expect("仪表盘给起飞提示");
    assert!(matches!(first, DashHint::Faster(_)), "先提示加速");
    assert!(hints.contains(&DashHint::PullUp), "够快了提示抬头");
    b.close(&dir).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
