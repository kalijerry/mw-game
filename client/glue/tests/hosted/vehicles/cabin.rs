//! 人站在开着的载具里：离座带着车的速度、起跳不掉队、读档还在原处。
use super::carry::{drive, moving, plain, view};
use super::kits::{board, put_down};
use crate::World;
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use std::time::Duration;

/// 走一拍，过真的 50 毫秒。
fn beat(b: &mut Stepper, input: FrameInput) {
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(50));
}

fn get_up(b: &mut Stepper) {
    b.frame(moving(0.0, true));
    b.until("离座", |b| b.game.driving().is_none()).unwrap();
}

#[test]
fn getting_up_from_a_moving_truck_keeps_the_player_aboard() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    let key = b.game.vehicles()[0];
    board(&mut b);
    drive(&mut b, 40);
    let speed = b.game.vehicle_pose(key).unwrap().velocity[2];
    assert!(speed < -2.0, "没开起来：{speed}");

    get_up(&mut b);
    assert_eq!(b.game.on_space().map(|(on, _)| on), Some(key));
    let now = b.game.vehicle_pose(key).unwrap().velocity[2];
    let mine = f64::from(b.game.player().body.vel.z);
    assert!((mine - now).abs() < 1.0, "人 {mine}，车 {now}");

    // 车还在滑，原地起跳落回车上。
    let jump = FrameInput {
        movement: MoveInput {
            jump: true,
            ..Default::default()
        },
        ..Default::default()
    };
    beat(&mut b, jump);
    for _ in 0..80 {
        beat(&mut b, FrameInput::default());
    }
    let (on, stood) = b.game.on_space().expect("还在车上");
    assert_eq!(on, key);

    let rest = b.game.vehicle_pose(key).unwrap().at;
    b.net.save(&dir).unwrap();
    drop(b);
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(20).unwrap();
    let after = b.game.vehicle_pose(key).expect("车还在").at;
    let apart = (0..3).map(|i| (after[i] - rest[i]).abs());
    assert!(apart.into_iter().all(|d| d < 0.2), "{rest:?} -> {after:?}");
    let (on, now) = b.game.on_space().expect("读档还站在车上");
    assert!(on == key && now.distance(stood) < 0.2, "{stood} -> {now}");
}
