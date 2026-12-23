//! 单机：生物和没人开的小船、坐骑站在开动的载具和旋转居住舱上，靠脚下的摩擦跟着走。
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;
mod kit;

use cargo_yard::{bare, idle, Yard, CORE, FLOOR};
use glam::{EulerRot, Quat, Vec3};
use mw_play::{RingSpinMode, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_runtime::Residency;
use mw_space_store::SpaceKey;

const DT: f32 = 1.0 / 60.0;

fn drive(forward: f32) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    }
}

/// 画面上它脚底在载具的哪里。
fn on_board(game: &VoxelGame, key: SpaceKey, id: u64) -> [f64; 3] {
    let pose = game.vehicle_pose(key).unwrap();
    let all = game.actor_instances(1.0);
    let at = all.iter().find(|a| a.id == id).unwrap().pos;
    pose.point_in(at.map(f64::from))
}

#[test]
fn creatures_and_idle_mounts_ride_a_moving_car() {
    let dir = std::env::temp_dir().join(format!("mw-deck-life-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    let top = CORE.y as f64 + 1.0;
    let spot = |x: f64, z: f64| {
        [CORE.x as f64 + x, top, CORE.z as f64 + z].map(|v| (v * 1_000.0) as mw_world::Coord)
    };
    let rider = y
        .game
        .spawn_passive_actor(spot(1.5, 1.5), Residency::Persistent);
    let mount = y
        .game
        .spawn_mount(Vec3::from(spot(-0.5, 1.5).map(|v| v as f32 / 1_000.0)), 0.0)
        .unwrap();
    y.run(&idle(), 2);
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.run(&idle(), 60);
    let from = y.game.vehicle_pose(key).unwrap().at;
    for id in [rider, mount] {
        let [_, up, _] = on_board(&y.game, key, id);
        assert!((up - 1.0).abs() < 0.03, "{id} 离甲板 {up}");
    }
    y.hover(key);
    y.fly(false);
    y.use_cell(key, [0, 0, 0]);
    assert_eq!(y.game.driving(), Some(key), "坐上去");
    y.run(&drive(1.0), 90);
    let at = y.game.vehicle_pose(key).unwrap().at;
    assert!((from[2] - at[2]).abs() > 3.0, "{from:?} {at:?}");
    for id in [rider, mount] {
        let [x, up, z] = on_board(&y.game, key, id);
        assert!((up - 1.0).abs() < 0.05, "{id} 离甲板 {up}");
        assert!(x.abs() < 3.2 && z.abs() < 3.5, "{id} 在 {x} {z}");
    }
}

#[test]
fn a_mount_and_a_boat_can_be_boarded_ridden_and_dismounted_on_a_moving_deck() {
    let dir = std::env::temp_dir().join(format!("mw-deck-ride-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    let top = CORE.y as f64 + 1.0;
    let spot = |x: f64, z: f64| {
        Vec3::new(
            (CORE.x as f64 + x) as f32,
            top as f32,
            (CORE.z as f64 + z) as f32,
        )
    };
    let mount = y.game.spawn_mount(spot(-0.5, 1.5), 0.0).unwrap();
    let boat = y.game.spawn_boat(spot(1.5, 1.5), 0.0).unwrap();
    y.run(&idle(), 2);
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.run(&idle(), 30);
    for id in [mount, boat] {
        assert!(y.game.board(id), "甲板上应能骑上 {id}");
        assert_eq!(y.game.riding(), Some(id));
        y.run(&idle(), 20);
        assert_eq!(y.game.riding(), Some(id), "甲板移动时不应被甩下");
        let [_, up, _] = on_board(&y.game, key, id);
        assert!((up - 1.0).abs() < 0.05, "{id} 离甲板 {up}");
        let (on_space, local_me) = y.game.on_space().expect("骑手应在甲板坐标系内");
        assert_eq!(on_space, key);
        assert!((local_me.y - 1.0).abs() < 1.5, "骑手高度 {local_me:?}");
        // 在甲板上往前驱动一下。
        let before_z = on_board(&y.game, key, id)[2];
        y.run(&drive(1.0), 30);
        let after_z = on_board(&y.game, key, id)[2];
        assert!(
            (after_z - before_z).abs() > 0.05,
            "{id} 未在甲板上前进：{before_z} -> {after_z}"
        );
        // 潜行下车，人和载具都留在甲板上。
        y.game.dismount();
        assert_eq!(y.game.riding(), None);
        y.run(&idle(), 10);
        let (still_space, feet) = y.game.on_space().expect("下车后人应在甲板上");
        assert_eq!(still_space, key);
        assert!((feet.y - 1.0).abs() < 1.2, "下车后人高度 {feet:?}");
        let [_, up, _] = on_board(&y.game, key, id);
        assert!((up - 1.0).abs() < 0.05, "下车后 {id} 离甲板 {up}");
    }
}

#[test]
fn the_station_wall_carries_a_creature_round() {
    let dir = std::env::temp_dir().join(format!("mw-station-life-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = kit::open_seeded(&dir);
    let spin = RingSpinMode::Forward { lap_seconds: 30.0 };
    let (key, _) = game.spawn_habitat_test_ring(spin).unwrap();
    game.return_to_ring_entrance(key).unwrap();
    for _ in 0..10 {
        game.frame(&FrameInput::default(), DT);
    }
    let feet = game.player().body.pos.as_vec3() + Vec3::new(0.0, 0.2, 0.0);
    let mm = feet.to_array().map(|v| (v * 1_000.0) as mw_world::Coord);
    let id = game.spawn_passive_actor(mm, Residency::Persistent);
    for _ in 0..1_800 {
        game.frame(&FrameInput::default(), DT);
    }
    // 转了一整圈，还踩在内壁上，头朝圆心。
    let (on, me) = game.on_space().expect("人还在环上");
    assert_eq!(on, key);
    let all = game.actor_instances(1.0);
    let a = all.iter().find(|a| a.id == id).unwrap();
    let away = Vec3::from(a.pos).distance(game.player().body.pos.as_vec3());
    assert!(away < 70.0, "{away} {me}");
    let turn = Quat::from_euler(EulerRot::YXZ, a.yaw, a.tilt[0], a.tilt[1]);
    let deck = game.deck_tilt(key.0, me.as_vec3().to_array()).unwrap();
    let lean = (turn * Vec3::Y).angle_between(deck * Vec3::Y);
    assert!(lean < 0.02, "头没朝圆心，差 {lean}");
}
