//! 吸物箱经真实右键、丢出和挖掘走服务端。节拍、存档与争抢见服务端 `factory::vacuum_tests`。
use super::misc_blast_kit::put;
use super::misc_flat::flat;
use super::misc_window_kit::{stash, stored, take};
use super::throws::throw;
use mw_net_glue::Stepper;
use mw_world::BlockPos;

/// 吸物箱的位置：脚边地面上，身侧三格。
const BOX: [i32; 3] = [0, 1, 3];

fn place(b: &mut Stepper) -> BlockPos {
    put(b, BOX, "base:chest_vacuum");
    b.at(BOX[0], BOX[1], BOX[2])
}

/// 要 `count` 个 `key`，朝 +x 全部丢出去（落点在吸取范围内、手够不着）。
fn toss(b: &mut Stepper, key: &str, count: u32) {
    b.hold(key, count).unwrap();
    b.aim([2.5, 2.5, 0.5]);
    let slot = b.inv.selected as u8;
    throw(b, slot, count).unwrap();
}

/// 地上各堆的编号、物品和件数。
fn piles(b: &Stepper) -> Vec<(u64, u32, u32)> {
    b.game
        .loose_items()
        .map(|d| (d.id, d.item, d.count))
        .collect()
}

#[test]
fn partial_then_full_container_leaves_the_same_pile_with_its_remainder() {
    let mut w = flat(2026);
    let b = &mut w.bench;
    let at = place(b);
    let max = 64;
    // 26 格泥土占满，最后一格石头只差 3 件。
    b.hold("dirt", 26 * max).unwrap();
    stash(b, at, "dirt");
    b.hold("stone", max - 3).unwrap();
    stash(b, at, "stone");
    assert_eq!(stored(b, at, "stone"), max - 3);
    toss(b, "stone", 8);
    b.beats_until("装满", 200, |b| stored(b, at, "stone") == max)
        .unwrap();
    let stone = b.items.id("stone").unwrap().0;
    b.until("剩 5 件", |b| {
        piles(b).iter().map(|p| (p.1, p.2)).eq([(stone, 5)])
    })
    .unwrap();
    let left = piles(b);
    for _ in 0..2 {
        b.beats(10).unwrap();
        assert_eq!(stored(b, at, "stone"), max);
        assert_eq!(piles(b), left);
    }
    take(b, at, "stone", 5);
    b.beats_until("腾出的位置吸回来", 100, |b| {
        piles(b).is_empty() && stored(b, at, "stone") == max
    })
    .unwrap();
}

#[test]
fn a_broken_vacuum_chest_spills_its_contents_and_stops_collecting() {
    let mut w = flat(2026);
    let b = &mut w.bench;
    let at = place(b);
    b.hold("stone", 7).unwrap();
    stash(b, at, "stone");
    b.aim([0.5, 2.0, 3.5]);
    b.dig(BOX).unwrap();
    b.beats(40).unwrap();
    b.sync(at).unwrap();
    let stone = b.items.id("stone").unwrap().0;
    let around = |b: &Stepper| {
        let ground = b.game.loose_items().filter(|d| d.item == stone);
        b.count("stone") + ground.map(|d| d.count).sum::<u32>()
    };
    assert_eq!(around(b), 7);
    assert!(b.chest(at).unwrap().is_none());
    b.beats(20).unwrap();
    assert_eq!(around(b), 7);
}
