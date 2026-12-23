//! 指令用到的游戏操作：种子与出生点、速度倍率、飞行许可、传送落点。
use super::{view, world, World};
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_player::FrameInput;

#[test]
fn spawn_seed_and_speed_are_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 7).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.command("/seed".into(), |b| !b.net.replies.is_empty())
        .unwrap();
    let (ok, said) = b.net.replies[0].clone();
    assert!(ok && said.starts_with("/seed 7 "), "{said}");
    assert!((b.game.spawn() - b.game.player().body.pos).length() < 0.01);
    b.game.set_speed_scale(2.5);
    assert_eq!(b.game.speed_scale(), 2.5);
}

#[test]
fn flight_needs_permission_and_ends_when_it_is_withdrawn() {
    let World {
        bench: mut b, _tmp, ..
    } = world(7);
    assert!(!b.game.set_flying(true));
    b.game.allow_flight(true);
    assert!(b.game.set_flying(true) && b.game.flying());
    b.game.allow_flight(false);
    b.frame(FrameInput::default());
    assert!(!b.game.flying());
}

#[test]
#[ignore = "服务端 /tp 拒绝未载入或卡在方块里的落点，旧单机会等区块载入再抬到地面"]
fn teleport_far_away_waits_for_chunks_then_stands_on_the_ground() {
    let World {
        bench: mut b, _tmp, ..
    } = world(7);
    let target = Vec3::new(400.5, 60.0, -300.5);
    let line = format!("/tp {} {} {}", target.x, target.y, target.z);
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let (ok, said) = b.net.replies[seen].clone();
    assert!(ok, "{said}");
    b.until("传送应当完成", |b| {
        b.game.remote_ready() && !b.game.teleporting() && b.game.player().body.on_ground
    })
    .unwrap();
    let p = b.game.player().body.pos;
    assert!((p.x as f32 - target.x).abs() < 0.01 && (p.z as f32 - target.z).abs() < 0.01);
    assert!(p.y.is_finite(), "站在地上：{p:?}");
}
