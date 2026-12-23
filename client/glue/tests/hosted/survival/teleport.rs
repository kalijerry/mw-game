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
