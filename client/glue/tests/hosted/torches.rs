//! 不挡身体的方块（火把）能放进自己站的格子；实心方块不能。
use super::{feet, look_down, right_click, world};
use mw_world::BlockRegistry;

/// 站在石台上低头看脚下，手持 `item` 右键一次，返回脚下那一格的方块名。
fn place_at_feet(item: &str) -> String {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(item, 1).unwrap();
    let pos = feet(b);
    look_down(b);
    right_click(b, pos);
    let block = b.game.block(pos).unwrap();
    b.game.registry().def(block).unwrap().name.clone()
}

#[test]
fn a_torch_goes_into_the_cell_you_stand_in() {
    assert_eq!(place_at_feet("torch"), "base:torch_floor");
}

#[test]
fn a_solid_block_does_not() {
    assert_eq!(place_at_feet("stone"), "base:air");
}
