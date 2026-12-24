//! 生存模式的玩家传送到转动的大环上，落脚后跟着环走，不打滑也不被拉回。
use super::clicks_ring::step;
use crate::{world, World};
use glam::DVec3;
use mw_net_glue::Stepper;
use mw_player::FrameInput;

/// 放一座大环，返回内侧最低处的落脚点。
fn raise(b: &mut Stepper) -> DVec3 {
    b.net.server_command("/ring".into());
    for _ in 0..400 {
        if b.game.ring_landing().is_some() {
            break;
        }
        step(b, FrameInput::default());
    }
    b.game.ring_landing().expect("看到大环")
}

/// 接下来 3 秒一直在环上，位置不变。
fn stands_still(b: &mut Stepper) {
    let landed = b.game.deck_pose().expect("站在环上").feet;
    for _ in 0..60 {
        step(b, FrameInput::default());
        let now = b.game.deck_pose().expect("还在环上").feet;
        let slid = (now[0] - landed[0]).hypot(now[2] - landed[2]);
        assert!(slid < 0.5, "打滑：{landed:?} {now:?}");
    }
}

#[test]
fn a_survival_player_teleported_onto_the_ring_rides_along() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    let at = raise(&mut b);
    b.net
        .server_command(format!("/tp {} {} {}", at.x, at.y, at.z));
    // 等区块、落到环面上。
    for _ in 0..80 {
        step(&mut b, FrameInput::default());
    }
    let from = b.game.player().body.pos;
    stands_still(&mut b);
    let moved = b.game.player().body.pos.distance(from);
    assert!(moved > 50.0, "环带着人走：{moved}");
}

/// 从环外掉下来的人在主世界里不动，脚下的环每秒走一百多格。服务端至多校正一两次就站稳，
/// 不会一直来回拉。
#[test]
fn a_survival_player_falling_onto_the_ring_soon_stands_still() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    let at = raise(&mut b);
    // 高出环的重力范围，传送时不会直接算作在环上。
    b.net
        .server_command(format!("/tp {} {} {}", at.x, at.y + 90.0, at.z));
    let on = (0..200).any(|_| {
        step(&mut b, FrameInput::default());
        b.game.deck_pose().is_some()
    });
    assert!(on, "没落到环上");
    for _ in 0..30 {
        step(&mut b, FrameInput::default());
    }
    stands_still(&mut b);
}
