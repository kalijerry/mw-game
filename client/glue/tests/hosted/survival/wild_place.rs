//! 手持植物右键：种得上就种，种不上也能当普通方块放。

use crate::{world, World};
use mw_world::BlockRegistry;

/// 石台上点 `aim`，返回 `cell` 处放出的方块名。
fn click_with(item: &str, aim: [f32; 3], cell: [i32; 3]) -> String {
    let mut w: World = world(7);
    let b = &mut w.bench;
    b.hold(item, 2).unwrap();
    b.aim(aim);
    b.click().unwrap();
    b.beats(3).unwrap();
    let at = b.at(cell[0], cell[1], cell[2]);
    b.sync(at).unwrap();
    let id = b.game.block(at).unwrap();
    b.game.registry().def(id).unwrap().name.clone()
}

#[test]
fn a_vine_can_be_placed_on_the_ground() {
    let got = click_with("leaf_vine", [0.5, 0.0, -1.5], [0, 0, -2]);
    assert_eq!(got, "base:leaf_vine");
}

#[test]
fn a_sapling_goes_beside_covered_soil() {
    let mut w: World = world(7);
    let b = &mut w.bench;
    b.set([0, 0, -2], "base:dirt").unwrap();
    b.set([0, 1, -2], "base:stone").unwrap();
    b.hold("sapling_oak", 2).unwrap();
    b.aim([0.5, 0.5, -1.0]);
    b.click().unwrap();
    b.beats(3).unwrap();
    let at = b.at(0, 0, -1);
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id("base:sapling_oak")));
}

#[test]
fn a_vine_goes_beside_a_block_it_cannot_hang_from() {
    let mut w: World = world(7);
    let b = &mut w.bench;
    b.set([0, 0, -2], "base:stone").unwrap();
    b.hold("leaf_vine", 2).unwrap();
    b.aim([0.5, 0.5, -1.0]);
    b.click().unwrap();
    b.beats(3).unwrap();
    let at = b.at(0, 0, -1);
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id("base:leaf_vine")));
}
