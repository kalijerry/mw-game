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
