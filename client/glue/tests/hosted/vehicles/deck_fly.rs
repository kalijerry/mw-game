//! 站在载具或大环上，双击跳跃一样能开创造飞行。
use super::cabin_ice::{build, launch};
use super::carry::{drive, fill, moving, plain};
use super::clicks_ring::{go, stay, step};
use super::kits::{board, put_down};
use crate::{creative, world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};

fn jump(down: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            jump: down,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// 桌面端切到创造时会许可飞行，这里照做，再双击跳跃。
fn double_tap(b: &mut Stepper) {
    b.game.allow_flight(true);
    for down in [true, false, true, false] {
        step(b, jump(down));
    }
}

fn height(b: &Stepper) -> f64 {
    b.game.player().body.pos.y
}

/// 从座位上起身，双击跳跃，再按住上升一秒；返回升了多高。
fn rise_from_seat(b: &mut Stepper) -> f64 {
    let key = b.game.driving().unwrap();
    b.frame(moving(0.0, true));
    b.until("离座", |b| b.game.driving().is_none()).unwrap();
    assert_eq!(b.game.on_space().map(|(on, _)| on), Some(key));
    let from = height(b);
    double_tap(b);
    assert!(b.game.flying(), "双击跳跃起飞");
    for _ in 0..20 {
        step(b, jump(true));
    }
    stay(b, 10);
    assert!(b.game.flying(), "一直在飞");
    height(b) - from
}

#[test]
fn a_creative_player_takes_off_from_a_moving_car() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    creative(&mut b);
    let mut parts = Vec::new();
    for x in -2i32..=2 {
        for z in -3i32..=2 {
            let block = match (x, z) {
                (0, 0) => "base:vehicle_core:south",
                (2 | -2, 0) => "base:vehicle_engine",
                _ => "base:planks",
            };
            parts.push(([x, 0, z], block));
            if x.abs() == 2 && (z == 2 || z == -3) {
                parts.push(([x, -1, z], "base:vehicle_wheel"));
            }
        }
    }
    let core = b.at(3, 2, -4);
    build(&b, core, parts);
    launch(&mut b, core);
    b.beats(20).unwrap();
    let key = b.game.driving().unwrap();
    drive(&mut b, 30);
    let speed = b.game.vehicle_pose(key).unwrap().velocity[2];
    assert!(speed.abs() > 2.0, "没开起来：{speed}");
    let up = rise_from_seat(&mut b);
    assert!(up > 5.0, "升起来了：{up}");
    assert!(b.game.on_space().is_none(), "离开以后不再跟着走");
    let rest = b.game.player().body.pos;
    stay(&mut b, 20);
    let moved = b.game.player().body.pos.distance(rest);
    assert!(moved < 0.5, "停在空中：{moved}");
}

#[test]
fn a_creative_player_takes_off_from_a_boat() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    fill(&mut b, [-6, -2, -30], [6, 0, -1], "base:water");
    put_down(&mut b, "vehicle_kit_boat", [0.5, 1.0, -2.5]);
    creative(&mut b);
    board(&mut b);
    // 驾驶座上面有顶棚，升到那里就顶住了。
    let up = rise_from_seat(&mut b);
    assert!(up > 1.0, "升起来了：{up}");
}

#[test]
fn a_creative_player_takes_off_from_the_ring() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.net.server_command("/ring".into());
    go(&mut b);
    double_tap(&mut b);
    assert!(b.game.flying(), "双击跳跃起飞");
    // 环边一百多格每秒，起飞以后不再被环带着走。
    let free = (0..20).any(|_| {
        stay(&mut b, 1);
        b.game.flying() && b.game.deck_pose().is_none()
    });
    assert!(free, "还在环上");
    // 至少再收一段权威移动回执；只有起飞当帧临时脱离也不算成功。
    stay(&mut b, 20);
    let corrections = b.net.corrections;
    stay(&mut b, 10);
    assert_eq!(b.net.corrections, corrections, "悬停后仍反复校正");
    assert!(
        b.game.flying() && b.game.deck_pose().is_none(),
        "被拉回环面"
    );
}
