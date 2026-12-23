//! 空手右键野生蜂巢：蜂王和雄蜂进背包，蜂巢消失。
use super::{world, World};

#[test]
fn a_bare_hand_takes_the_wild_hive() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    b.set([0, 0, -2], "base:wild_hive_frost").unwrap();
    b.aim([0.5, 0.5, -1.5]);
    b.click().unwrap();
    b.until("收下蜂群", |b| {
        b.count("bee_queen") == 1 && b.count("bee_drone") == 1
    })
    .unwrap();
    assert_eq!(b.game.block(b.at(0, 0, -2)), Some(mw_world::AIR));
}
