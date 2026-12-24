//! 生存模式的玩家传送到转动的大环上，落脚后跟着环走，不打滑也不被拉回。
use super::clicks_ring::step;
use crate::{world, World};
use mw_player::FrameInput;

#[test]
fn a_survival_player_teleported_onto_the_ring_rides_along() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    b.net.server_command("/ring".into());
    for _ in 0..400 {
        if b.game.ring_landing().is_some() {
            break;
        }
        step(&mut b, FrameInput::default());
    }
    let at = b.game.ring_landing().expect("看到大环");
    b.net
        .server_command(format!("/tp {} {} {}", at.x, at.y, at.z));
    // 等区块、落到环面上。
    let mut landed = None;
    for _ in 0..80 {
        step(&mut b, FrameInput::default());
        landed = b.game.deck_pose();
    }
    let landed = landed.expect("站在环上").feet;
    let from = b.game.player().body.pos;
    for _ in 0..60 {
        step(&mut b, FrameInput::default());
        let now = b.game.deck_pose().expect("还在环上").feet;
        let slid = (now[0] - landed[0]).hypot(now[2] - landed[2]);
        assert!(slid < 0.5, "打滑：{landed:?} {now:?}");
    }
    let moved = b.game.player().body.pos.distance(from);
    assert!(moved > 50.0, "环带着人走：{moved}");
}
