//! 滑翔翼（原单机规则）：拿在主手时下落变慢、朝视线方向前进、落地不受坠落伤害。
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use std::time::Duration;

/// 起跳高度（相对石台面）。
const HEIGHT: i32 = 12;

/// 客户端一帧、服务端一拍；按实时节奏走，位姿才来得及上报。
fn step(b: &mut Stepper, input: FrameInput) {
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(48));
}

/// 空手传到石台上空；`equip` 为真时在空中按数字键拿出滑翔翼（等回执时不会先滑出石台）。
/// 返回传送前生命。
fn jump(w: &mut World, equip: bool) -> u32 {
    let b = &mut w.bench;
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in 3..=HEIGHT + 2 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    b.hold("glider", 1).unwrap();
    let glider = b.inv.held().expect("拿着滑翔翼").item;
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == glider))
        .expect("在快捷栏里");
    b.frame(FrameInput {
        slot_key: Some(8),
        ..Default::default()
    });
    b.settle().unwrap();
    assert!(b.inv.held().is_none(), "滑翔翼在快捷栏但不在手上");
    b.beats(5).unwrap();
    let hp = b.game.vitals_view().health;
    let o = b.at(0, 0, 0);
    let to = [
        o.x as f64 - 0.5,
        (o.y + HEIGHT as mw_world::Coord) as f64,
        o.z as f64 + 0.5,
    ];
    b.command(format!("/tp {} {} {}", to[0], to[1], to[2]), |b| {
        let p = b.game.player().body.pos;
        (p.x - to[0]).abs() < 0.5 && (p.y - to[1]).abs() < 1.0
    })
    .unwrap();
    if equip {
        step(
            b,
            FrameInput {
                slot_key: Some(slot),
                ..Default::default()
            },
        );
    }
    hp
}

/// 空中走一秒（先等水平速度起来），返回（下落高度，沿视线的水平路程）。
fn one_second(b: &mut Stepper) -> (f64, f64) {
    // /tp 之后前面的区块还没到时水平走不动，等走起来再量。
    for _ in 0..100 {
        step(b, FrameInput::default());
        let v = b.game.player().body.vel;
        if v.x.hypot(v.z) > 0.0 {
            break;
        }
    }
    let from = b.game.player().body.pos;
    let yaw = f64::from(b.game.player().look.yaw);
    for _ in 0..20 {
        step(b, FrameInput::default());
    }
    let to = b.game.player().body.pos;
    let ahead = (to.x - from.x) * yaw.sin() - (to.z - from.z) * yaw.cos();
    (from.y - to.y, ahead)
}

#[test]
fn a_held_glider_slows_the_fall_and_carries_the_player_forward() {
    let mut w = world(2026);
    jump(&mut w, true);
    let (fell, ahead) = one_second(&mut w.bench);
    assert!((fell - 2.0).abs() < 0.2, "每秒下落 2 格：{fell}");
    assert!((ahead - 8.0).abs() < 0.5, "每秒前进 8 格：{ahead}");
}

#[test]
fn a_glider_that_is_not_in_hand_does_nothing() {
    let mut w = world(2026);
    jump(&mut w, false);
    let b = &mut w.bench;
    let from = b.game.player().body.pos;
    for _ in 0..14 {
        step(b, FrameInput::default());
    }
    let to = b.game.player().body.pos;
    assert!(from.y - to.y > 3.0, "照常自由下落：{}", from.y - to.y);
    assert!((to.x - from.x).hypot(to.z - from.z) < 0.1, "不会前进");
}

/// 边滑边转视线（一秒一圈），落回石台上。
fn circle_down(b: &mut Stepper, sneak: bool) {
    let floor = b.at(0, 0, 0).y as f64;
    let turn = std::f32::consts::TAU / 20. / b.game.player().cfg.sensitivity;
    for _ in 0..200 {
        step(
            b,
            FrameInput {
                mouse_delta: glam::Vec2::new(turn, 0.),
                movement: MoveInput {
                    sneak,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        if b.game.player().body.on_ground {
            break;
        }
    }
    assert!(b.game.player().body.on_ground, "落地");
    let y = b.game.player().body.pos.y;
    assert!((y - floor).abs() < 0.1, "落在石台上：{y}");
    for _ in 0..20 {
        step(b, FrameInput::default());
    }
}

#[test]
fn landing_with_a_glider_takes_no_fall_damage() {
    let mut w = world(2026);
    let hp = jump(&mut w, true);
    circle_down(&mut w.bench, false);
    assert_eq!(w.bench.game.vitals_view().health, hp);
}

#[test]
fn the_same_drop_without_the_glider_in_hand_hurts() {
    let mut w = world(2026);
    let hp = jump(&mut w, false);
    w.bench
        .beats_until("对照：空手落下受伤", 150, |b| {
            b.game.vitals_view().health < hp
        })
        .unwrap();
}

#[test]
fn sneaking_while_gliding_still_lands_unhurt() {
    let mut w = world(2026);
    let hp = jump(&mut w, true);
    circle_down(&mut w.bench, true);
    assert_eq!(w.bench.game.vitals_view().health, hp);
}
