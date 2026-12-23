//! `/tp` 到世界下方也要能过去（虚空里没有可站的地方）。
use crate::world;

#[test]
fn teleporting_into_the_void_works() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.command("/tp 0.5 -200 0.5".into(), |b| {
        b.game.player().body.pos.y < -100.0
    })
    .unwrap();
}

#[test]
fn teleporting_into_solid_ground_lifts_the_player_out() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let ground = b.at(3, 0, 0);
    for up in 0..3 {
        b.set([3, up, 0], "base:stone").unwrap();
    }
    for up in 3..6 {
        b.set([3, up, 0], "base:air").unwrap();
    }
    let line = format!(
        "/tp {} {} {}",
        ground.x as f64 + 0.5,
        ground.y,
        ground.z as f64 + 0.5
    );
    let top = ground.y as f64 + 3.0;
    b.command(line, |b| (b.game.player().body.pos.y - top).abs() < 0.01)
        .unwrap();
    // 服务端认的也是抬出来的位置：走几拍不会被拉回去。
    b.beats(20).unwrap();
    assert!((b.game.player().body.pos.y - top).abs() < 0.01);
}

/// 人已经在远处时再传送（#3749）：从前服务端把视距挪到目的地后认为人不在场了，一律拒绝。
#[test]
fn a_player_far_from_spawn_can_teleport_again() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for x in [300.5, -300.5, 0.5] {
        let line = format!("/tp {x} 120 {x}");
        b.command(line, |b| (b.game.player().body.pos.x - x).abs() < 1.0)
            .unwrap();
        b.beats(20).unwrap();
    }
}

/// 区块迟迟装不上时客户端没有位置可报，在场不能因此过期。
#[test]
fn a_slow_arrival_does_not_drop_the_player_from_the_session() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.net.server_command("/tp 300.5 120 300.5".into());
    // 这几秒客户端一帧也不走，服务端照常推进：和画面卡住、区块迟迟不到是一回事。比在场租约长。
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        b.net.tick().unwrap();
    }
    b.until("到远处落脚", |b| {
        b.game.player().body.pos.x > 200.0 && b.game.remote_ready() && b.game.landed()
    })
    .unwrap();
    b.beats(20).unwrap();
    b.command("/tp 0.5 120 0.5".into(), |b| {
        b.game.player().body.pos.x < 100.0
    })
    .unwrap();
}
