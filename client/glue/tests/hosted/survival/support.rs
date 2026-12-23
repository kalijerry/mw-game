//! 脚下的支撑没了：门两格一起掉，火把掉成物品。
use crate::{right_click, world};
use mw_net_glue::Stepper;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn name(b: &Stepper, pos: BlockPos) -> Option<String> {
    let block = b.game.block(pos)?;
    Some(b.game.registry().def(block)?.name.clone())
}

/// 撤掉 `rel` 下面那格地面，走过去把掉下来的东西捡起来。
fn pull_floor(b: &mut Stepper, rel: [i32; 3], item: &str) {
    b.set([rel[0], rel[1] - 1, rel[2]], "base:air").unwrap();
    let at = b.at(rel[0], rel[1], rel[2]);
    b.beats_until("支撑没了", 40, |b| b.game.block(at) == Some(AIR))
        .unwrap();
    // 掉下去的东西落在坑里，垫回地面前人站过去。
    b.aim([0.5, -0.5, -0.5]);
    b.walk(6);
    b.beats_until("捡到掉落物", 80, |b| b.count(item) > 0)
        .unwrap();
}

#[test]
fn a_door_loses_both_halves_and_drops_one_door() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("wooden_door", 1).unwrap();
    b.aim([0.5, 0.0, -0.5]);
    let lower = b.at(0, 0, -1);
    right_click(b, lower);
    let upper = b.at(0, 1, -1);
    b.until("门的两半", |b| {
        name(b, upper).is_some_and(|n| n.contains("door"))
    })
    .unwrap();
    b.until("门出了背包", |b| b.count("wooden_door") == 0)
        .unwrap();
    pull_floor(b, [0, 0, -1], "wooden_door");
    b.sync(upper).unwrap();
    assert_eq!(b.game.block(upper), Some(AIR), "上半格也拆掉");
    b.beats(20).unwrap();
    assert_eq!(b.count("wooden_door"), 1, "只掉一扇");
}

#[test]
fn a_torch_that_loses_its_support_drops_as_an_item() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([0, 0, -1], "base:torch_floor").unwrap();
    pull_floor(b, [0, 0, -1], "torch");
    assert_eq!(b.count("torch"), 1);
}
