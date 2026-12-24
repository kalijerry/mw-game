//! 掉出世界致死（原单机用例，#3351）。深处可能埋在石头里，和原用例一样只断言死亡。
use crate::world;

#[test]
fn falling_into_the_void_kills() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.command("/tp 0.5 -200 0.5".into(), |b| {
        b.game.player().body.pos.y < -100.0
    })
    .unwrap();
    b.beats_until("掉出世界致死", 600, |b| {
        b.net.died.is_some() && b.game.vitals_view().dead
    })
    .unwrap();
}
