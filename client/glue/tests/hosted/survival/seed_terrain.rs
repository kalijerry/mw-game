//! 同一个种子开两个世界：落点和脚下的地形一样。
use crate::{feet, world};
use mw_net_glue::Stepper;
use mw_world::BlockId;

/// 脚下第四格的方块，在台面以下，是生成出来的地形。
fn below(b: &mut Stepper) -> Option<BlockId> {
    let at = feet(b).offset([0, -4, 0]);
    b.until("脚下区块到齐", |b| b.game.block(at).is_some())
        .unwrap();
    b.game.block(at)
}

#[test]
fn the_same_seed_gives_the_same_spawn_and_ground() {
    let (mut a, mut b) = (world(7), world(7));
    assert_eq!(
        a.bench.game.player().body.pos,
        b.bench.game.player().body.pos
    );
    assert_eq!(feet(&a.bench), feet(&b.bench));
    assert_eq!(below(&mut a.bench), below(&mut b.bench));
}
