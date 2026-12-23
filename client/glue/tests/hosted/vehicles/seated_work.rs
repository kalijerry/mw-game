//! 坐在驾驶位上边开边放、边挖车上的方块。
use super::carry::{corner, moving, plain};
use super::kits::{board_and_drive, put_down};
use crate::World;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::AIR;
use std::time::Duration;

/// 开着车走一帧。
fn roll(b: &mut Stepper, mut input: FrameInput) {
    input.movement = moving(1.0, false).movement;
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(48));
}

/// 边开边把视线转到车上的 `local` 点。
fn look(b: &mut Stepper, local: [f32; 3]) {
    let key = b.game.vehicles()[0].0;
    let at = b.game.deck_point(key, local).unwrap().as_vec3() - corner(b);
    b.aim(at.to_array());
    roll(b, FrameInput::default());
}

#[test]
fn a_driver_places_and_digs_on_the_vehicle_while_moving() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    board_and_drive(&mut b, 45);
    b.hold("plank", 3).unwrap();
    let key = b.game.vehicles()[0];
    // 车头前方的甲板，斜着往下看。
    let floor = [0.5, 0.0, -1.5];
    for _ in 0..3 {
        look(&mut b, floor);
    }
    let [x, y, z] = b.game.space_aim().expect("准星在车板上").cell;
    let cell = mw_world::BlockPos::new(x, y + 1, z);
    let plank = b.block_id("base:planks");
    let click = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    roll(&mut b, click);
    for _ in 0..60 {
        roll(&mut b, FrameInput::default());
    }
    assert_eq!(b.game.space_block(key, cell), Some(plank), "坐着、开着能放");
    // 座位挡着近处：按准星落在哪一格上下挪视线，直到对准刚放的那一块。
    let gone = (0..600).any(|_| {
        let nudge = match b.game.space_aim().map(|a| a.cell) {
            Some(at) if at.map(i64::from) == [0, cell.y, cell.z] => 0.0,
            Some([_, _, z]) if i64::from(z) < cell.z => 4.0,
            Some(_) => -4.0,
            None => 4.0,
        };
        let held = FrameInput {
            attack_held: true,
            mouse_delta: glam::Vec2::new(0.0, nudge),
            ..Default::default()
        };
        roll(&mut b, held);
        b.game.space_block(key, cell) == Some(AIR)
    });
    assert!(gone, "坐着也能挖");
    assert_eq!(b.game.driving(), Some(key), "还在开");
}
