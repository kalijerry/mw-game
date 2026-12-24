//! 试玩场景里的卡车：直着开到站台边刹住，两个对接口各送各的。

use mw_factory_host::TankWindow;
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_play::{LockWindow, RemoteCmd};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry, Coord};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 卡车的驾驶座和站台的两个口，相对地面。
const CORE: [i32; 3] = [18, 3, -17];
const SHED_IN: [i32; 3] = [23, 3, -43];
const SHED_OUT: [i32; 3] = [23, 3, -44];
const SPOUT: [i32; 3] = [23, 3, -42];

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(coord(x), coord(FLAT_SURFACE as i32 + y), coord(z))
}

fn cell(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 走一拍，过真的 50 毫秒。
fn beat(b: &mut Stepper, input: &FrameInput) {
    b.frame(*input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(50));
}

fn run(b: &mut Stepper, input: &FrameInput, beats: u32) {
    for _ in 0..beats {
        beat(b, input);
    }
}

/// 服务端对接口里 `item` 的件数。
fn count(b: &Stepper, at: BlockPos, item: &str) -> u32 {
    let (p, item) = (cell(at), item.to_owned());
    let count = move |s: &mut Scene<'_>| s.count(p, &item).unwrap();
    b.net.stage(count).unwrap()
}

#[test]
fn the_truck_trades_cargo_at_the_station() {
    let dir = std::env::temp_dir().join(format!("mw-truck-{}", std::process::id()));
    mw_trials::build("vehicles", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 2,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    let [x, y, z] = cell(at([18, 8, -20]));
    b.command(format!("/tp {x} {y} {z}"), |b| {
        b.game.block(at([18, 8, -20])).is_some()
    })
    .unwrap();
    run(&mut b, &FrameInput::default(), 150);
    let seat = b
        .game
        .block(at(CORE))
        .and_then(|id| b.game.registry().def(id));
    assert!(seat.is_some_and(|d| d.name.starts_with("base:vehicle_core")));

    let core = cell(at(CORE));
    let key = b
        .net
        .command(RemoteCmd::Vehicle {
            op: 0,
            id: 0,
            pos: core,
        })
        .unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&key).expect("有回话").expect("出发");
    b.until("车出现了", |b| b.game.vehicles().len() == 1)
        .unwrap();
    let key = b.game.vehicles()[0];
    let from = b.game.vehicle_pose(key).unwrap().at;

    let mut go = FrameInput::default();
    go.movement.forward = 1.0;
    let mut brake = FrameInput::default();
    brake.movement.jump = true;
    let ahead = |b: &Stepper| from[2] - b.game.vehicle_pose(key).unwrap().at[2];
    // 慢慢开，快到了就刹车，停下还差得远再往前挪。
    for _ in 0..800 {
        let pose = b.game.vehicle_pose(key).unwrap();
        let left = 30.0 - ahead(&b);
        if left < 1.0 && pose.velocity[2].abs() < 0.1 {
            break;
        }
        let keys = if left > pose.velocity[2].powi(2) / 8.0 + 0.5 {
            &go
        } else {
            &brake
        };
        beat(&mut b, keys);
    }
    let gone = ahead(&b);
    assert!((gone - 30.0).abs() < 1.5, "没停在站台边：开了 {gone:.1} 格");
    run(&mut b, &brake, 160);
    assert_eq!(count(&b, at(SHED_IN), "cobble"), 256, "没有卸货");
    assert_eq!(count(&b, at(SHED_OUT), "coal"), 0, "没有装车");
    let data = b.machine(at(SPOUT)).unwrap().expect("供液口");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let tank = TankWindow::decode(inner).unwrap();
    assert_eq!(tank.total(), 0, "没有加水");
    drop(b);
    std::fs::remove_dir_all(&dir).unwrap();
}
