//! 指令换掉床的一半，另一半不能留在原地。

use crate::{world, World};

#[test]
fn clearing_one_half_of_a_bed_by_command_takes_both() {
    let mut w: World = world(7);
    let b = &mut w.bench;
    b.hold("bed", 1).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    b.click().unwrap();
    b.beats(3).unwrap();
    let (foot, head) = (b.at(0, 0, -2), b.at(0, 0, -3));
    b.sync(head).unwrap();
    assert_ne!(b.game.block(head), Some(mw_world::AIR));
    b.set([0, 0, -2], "base:air").unwrap();
    b.beats(3).unwrap();
    b.sync(head).unwrap();
    assert_eq!(b.game.block(foot), Some(mw_world::AIR));
    assert_eq!(b.game.block(head), Some(mw_world::AIR));
}
