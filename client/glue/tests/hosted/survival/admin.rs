//! 出生点、种子、移速和飞行许可（原单机用例，#3351）。
use crate::{world, World};
use mw_player::FrameInput;

#[test]
fn spawn_seed_and_speed_are_reported() {
    let World {
        bench: mut b,
        dir: _,
        _tmp,
    } = world(7);
    assert!((b.game.spawn() - b.game.player().body.pos).length() < 0.01);
    // 种子只在服务端，向它问。
    let before = b.net.replies.len();
    b.command("/seed".into(), |b| b.net.replies.len() > before)
        .unwrap();
    let (ok, line) = b.net.replies.last().unwrap();
    assert!(*ok && line.starts_with("/seed 7 "), "{line}");
    b.game.set_speed_scale(2.5);
    assert_eq!(b.game.speed_scale(), 2.5);
}

#[test]
fn flight_needs_permission_and_ends_when_it_is_withdrawn() {
    let mut w = world(7);
    let b = &mut w.bench;
    assert!(!b.game.set_flying(true));
    b.game.allow_flight(true);
    assert!(b.game.set_flying(true) && b.game.flying());
    b.game.allow_flight(false);
    b.frame(FrameInput::default());
    assert!(!b.game.flying());
}
