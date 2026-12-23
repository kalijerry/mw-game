//! 地上还有掉落物时存档重开，之后照样挖得动。
use super::{view, world, World};
use mw_net_glue::Stepper;
use mw_world::AIR;

/// 在身前两格摆一块泥土挖掉。
fn dig_dirt(b: &mut Stepper) {
    b.set([0, 0, -3], "base:dirt").unwrap();
    b.aim([0.5, 0.5, -2.5]);
    b.dig([0, 0, -3]).unwrap();
    b.sync(b.at(0, 0, -3)).unwrap();
    assert_eq!(b.game.block(b.at(0, 0, -3)), Some(AIR));
}

#[test]
fn a_world_saved_with_drops_on_the_ground_can_still_be_dug_after_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    dig_dirt(&mut b);
    b.until("地上有掉落物", |b| b.game.loose_items().count() > 0)
        .unwrap();
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(20).unwrap();
    dig_dirt(&mut b);
}
