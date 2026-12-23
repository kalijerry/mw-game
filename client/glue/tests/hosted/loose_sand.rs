//! 重力与支撑：植物失去支撑会掉，沙落在火把上不挤占别处，炸开沙柱后剩下的照样下落。
use super::{creative, world};
use mw_play::RemoteCmd;
use mw_world::AIR;
use std::time::Duration;

#[test]
fn a_plant_goes_when_the_block_under_it_goes() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([2, 3, 0], "base:stone").unwrap();
    b.set([2, 4, 0], "base:grass_tuft").unwrap();
    let at = b.at(2, 4, 0);
    b.beats(60).unwrap();
    b.sync(at).unwrap();
    assert_eq!(
        b.game.block(at),
        Some(b.block_id("base:grass_tuft")),
        "有石头托着时不动"
    );
    b.set([2, 3, 0], "base:air").unwrap();
    b.beats_until("石头一拿走草就掉了", 100, |b| {
        b.game.block(at) == Some(AIR)
    })
    .unwrap();
}

#[test]
fn sand_landing_on_a_torch_neither_replaces_it_nor_drifts() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for dx in 2..=4 {
        for dz in -1..=1 {
            b.set([dx, 3, dz], "base:stone").unwrap();
            for dy in 4..=10 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    b.set([3, 4, 0], "base:torch_floor").unwrap();
    b.set([3, 9, 0], "base:sand").unwrap();
    let (torch, start) = (b.at(3, 4, 0), b.at(3, 9, 0));
    b.beats(80).unwrap();
    b.sync(start).unwrap();
    b.until("下落体清掉", |b| b.game.vehicles().is_empty())
        .unwrap();
    assert_eq!(b.game.block(start), Some(AIR));
    assert_eq!(
        b.game.block(torch),
        Some(b.block_id("base:torch_floor")),
        "火把不得被沙盖掉"
    );
    let sand = b.block_id("base:sand");
    for dx in 2..=4 {
        for dz in -1..=1 {
            for dy in 4..=6 {
                assert_ne!(b.game.block(b.at(dx, dy, dz)), Some(sand));
            }
        }
    }
}

#[test]
fn sand_surviving_a_blast_still_falls_as_a_body() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    for dx in 1..=5 {
        for dz in -2..=2 {
            b.set([dx, -1, dz], "base:stone").unwrap();
            for dy in 0..=12 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    b.set([3, 2, 0], "base:tnt").unwrap();
    for dy in 3..=11 {
        b.set([3, dy, 0], "base:sand").unwrap();
    }
    let bomb = b.at(3, 2, 0);
    b.hold("torch", 1).unwrap();
    let pos = [bomb.x, bomb.y, bomb.z];
    let key = b.net.command(RemoteCmd::Interact { pos }).unwrap();
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "点燃炸药");
    let mut saw_rigid = false;
    for _ in 0..200 {
        b.beats(1).unwrap();
        // 下落体的画面按墙钟轮询，走太快会整段错过。
        std::thread::sleep(Duration::from_millis(48));
        saw_rigid |= !b.game.vehicles().is_empty();
        if saw_rigid && b.game.vehicles().is_empty() {
            break;
        }
    }
    assert!(saw_rigid, "爆炸破坏部分沙柱后，存活沙块仍应经刚体下落");
}
