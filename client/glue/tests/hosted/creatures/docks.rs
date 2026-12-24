//! 停靠点传送：没成形的熔星炉生存身份去不了；创造身份去了客户端要跟过去（#3692）。
use crate::{creative, world};
use mw_player::FrameInput;

#[test]
fn a_standing_player_is_moved_to_a_nearby_dock() {
    let mut w = world(7);
    let b = &mut w.bench;
    creative(b);
    b.set([0, 6, 0], "base:star_forge_core_controller").unwrap();
    b.beats(40).unwrap();
    let before = b.game.player().body.pos;
    b.net.replies.clear();
    b.net.server_command("/dock 1".into());
    b.until("回话", |b| !b.net.replies.is_empty()).unwrap();
    // 客户端照常走帧两秒：比静止时的心跳间隔长。
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < end {
        b.frame(FrameInput::default());
        b.net.tick().unwrap();
    }
    let after = b.game.player().body.pos;
    assert!(
        (after.x - before.x).hypot(after.z - before.z) > 3.0,
        "{before} -> {after} {:?}",
        b.net.replies
    );
}

#[test]
fn an_unfinished_forge_refuses_a_survival_player() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([0, 6, 0], "base:star_forge_core_controller").unwrap();
    b.beats(40).unwrap();
    let before = b.game.player().body.pos;
    b.net.replies.clear();
    b.net.server_command("/dock 1".into());
    b.until("回话", |b| !b.net.replies.is_empty()).unwrap();
    assert!(!b.net.replies[0].0, "{:?}", b.net.replies);
    b.beats(20).unwrap();
    let after = b.game.player().body.pos;
    assert!((after - before).length() < 0.5, "{before} -> {after}");
}
