//! 极远处（±999 亿格）单机本地宿主载具：组装、出发、行驶、停车放回，结果与原点一致。
use super::carry::{moving, plain};
use crate::{creative, World};
use mw_net_glue::Stepper;
use mw_play::RemoteCmd;
use mw_world::{BlockPos, Coord};

/// 将近一千亿格，远超 `mw_vehicle::FARTHEST`（262,144 格）。
const EDGE: Coord = 99_900_000_000;
/// 车体核心相对场地原点的偏移：轮子落在平地上方一格，距离玩家小于 `AWAY`（6 格）以免刚出发时服务端误判离座。
const CORE: [i32; 3] = [0, 1, -4];

fn cell(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

fn send_vehicle(b: &mut Stepper, op: u8, id: u32, pos: [Coord; 3]) -> Result<(), String> {
    let key = b
        .net
        .command(RemoteCmd::Vehicle { op, id, pos })
        .ok_or_else(|| "无法发送载具命令".to_owned())?;
    b.settle()?;
    b.net
        .outcomes
        .remove(&key)
        .ok_or_else(|| "缺少载具命令回执".to_owned())?
}

/// 在场地原点北侧用方块搭一辆 5×5 小车（木板车身、四角车轮、两台发动机、朝北核心）。
fn build_car(b: &mut Stepper) -> BlockPos {
    let core = b.at(CORE[0], CORE[1], CORE[2]);
    let mut sets = Vec::new();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => "base:vehicle_core:south",
                (1, 0) => "base:vehicle_engine",
                _ => "base:planks",
            };
            sets.push((core.offset([x, 0, z]), block));
            if (x.abs(), z.abs()) == (2, 2) {
                sets.push((core.offset([x, -1, z]), "base:vehicle_wheel"));
            }
        }
    }
    for &(p, name) in &sets {
        let cmd = format!("/setblock {} {} {} {name}", p.x, p.y, p.z);
        b.net.server_command(cmd);
    }
    let core_id = b.block_id("base:vehicle_core:south");
    let wheel_id = b.block_id("base:vehicle_wheel");
    b.until("小车搭好了", |b| {
        b.game.block(core) == Some(core_id)
            && b.game.block(core.offset([2, -1, 2])) == Some(wheel_id)
            && b.game.block(core.offset([-2, -1, -2])) == Some(wheel_id)
    })
    .unwrap();
    core
}

/// 等客户端载具镜像姿态在连续两次轮询间稳定下来（不推进世界、不发油门）。
fn settle_pose(b: &mut Stepper) -> [f64; 3] {
    let key = b.game.vehicles()[0];
    let mut prev = b.game.vehicle_pose(key).unwrap().at;
    let mut steady = std::time::Instant::now();
    let deadline = steady + std::time::Duration::from_secs(3);
    while steady.elapsed() < std::time::Duration::from_millis(320)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(40));
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let now = b.game.vehicle_pose(key).unwrap().at;
        let moved = (0..3).any(|i| (now[i] - prev[i]).abs() > 1e-4);
        if moved {
            prev = now;
            steady = std::time::Instant::now();
        }
    }
    prev
}

/// 按住前进 `beats` 拍，并确保异步驾驶按键线程在每拍 `tick()` 之前有机会发出最新操作。
fn drive_synced(b: &mut Stepper, beats: usize) {
    b.frame(moving(1.0, false));
    std::thread::sleep(std::time::Duration::from_millis(80));
    for _ in 0..beats {
        b.frame(moving(1.0, false));
        std::thread::sleep(std::time::Duration::from_millis(55));
        b.net.tick().unwrap();
    }
}

/// 返回 `(前向位移, 横向偏移)`。
fn assemble_drive_and_park(b: &mut Stepper, x: Coord, y: Coord, z: Coord) -> (f64, f64) {
    b.go([x, y, z]).unwrap();
    let core = build_car(b);
    let air = b.block_id("base:air");
    let core_id = b.block_id("base:vehicle_core:south");

    send_vehicle(b, 0, 0, cell(core)).unwrap();
    b.until("客户端看到已出发的载具", |b| {
        b.game.vehicles().len() == 1 && b.game.driving().is_some()
    })
    .unwrap();
    b.until("原处方块已收进载具", |b| {
        b.game.block(core) == Some(air)
    })
    .unwrap();
    // 让刚下车的车身在平地上落稳，再开始计步行驶。
    b.beats(20).unwrap();

    let key = b.game.vehicles()[0];
    let start = settle_pose(b);
    drive_synced(b, 40);
    let moved = settle_pose(b);
    let forward = start[2] - moved[2];
    let aside = moved[0] - start[0];
    assert!(forward > 2.0, "({x}, {z}) 没往前开：{start:?} -> {moved:?}");
    assert!(aside.abs() < 0.5, "({x}, {z}) 直行偏了 {aside} 格");
    let player_z = b.game.player().body.pos.z;
    assert!(
        (player_z - moved[2]).abs() < 2.0,
        "({x}, {z}) 玩家没跟上：{player_z} vs {}",
        moved[2]
    );

    // 离座拉手刹等停稳，再停回成方块。
    b.frame(moving(0.0, true));
    b.until("已离座", |b| b.game.driving().is_none()).unwrap();
    let mut stopped = moved;
    let mut last = Ok(());
    for _ in 0..300 {
        if let Some(pose) = b.game.vehicle_pose(key) {
            stopped = pose.at;
        }
        last = send_vehicle(b, 3, key.0, [0; 3]);
        if last.is_ok() {
            break;
        }
        b.beats(2).unwrap();
    }
    last.unwrap_or_else(|e| panic!("({x}, {z}) 停不回地面：{e}"));
    b.until("载具已收成方块", |b| b.game.vehicles().is_empty())
        .unwrap();

    let approx_z = stopped[2].floor() as Coord;
    let approx_x = stopped[0].floor() as Coord;
    let find_core = |b: &mut Stepper| {
        (-6i32..=6)
            .flat_map(|dx| (-6i32..=6).flat_map(move |dz| (0i32..=4).map(move |dy| [dx, dy, dz])))
            .map(|[dx, dy, dz]| {
                BlockPos::new(
                    approx_x + dx as Coord,
                    y + dy as Coord,
                    approx_z + dz as Coord,
                )
            })
            .any(|p| b.game.block(p) == Some(core_id))
    };
    b.until("停车后核心回到地面", find_core)
        .unwrap_or_else(|e| {
            panic!("({x}, {z}) 停车后在 ({approx_x}, *, {approx_z}) 附近没找到核心：{e}")
        });
    (forward, aside)
}

#[test]
fn a_car_assembles_drives_and_parks_at_the_far_edges() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    creative(&mut b);

    let surface_y = b.at(0, 0, 0).y;
    let (near_fwd, near_aside) = assemble_drive_and_park(&mut b, 0, surface_y, 0);
    assert!(near_fwd > 2.0 && near_aside.abs() < 0.5);

    for (x, z) in [(EDGE, -EDGE), (-EDGE, EDGE)] {
        let (fwd, aside) = assemble_drive_and_park(&mut b, x, surface_y, z);
        // 开多远跟每帧实际过了多久有关，原点自己几次跑也差出两成；精度坏了会是不动或乱跳。
        assert!(
            (fwd - near_fwd).abs() < near_fwd * 0.35,
            "({x}, {z}) 行驶距离与原点差异过大：{fwd} vs {near_fwd}"
        );
        assert!(aside.abs() < 0.5, "({x}, {z}) 横向偏移：{aside}");
    }
}
