//! 范围和连锁挖掘：额外的格子逐格过服务端的权限与触达核对（#3715）。
use crate::world;
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use mw_world::AIR;

/// 拿上带 `ench` 的铁镐。
fn pick(b: &mut Stepper, ench: &str) {
    let item = b.items.id("iron_pick").unwrap();
    b.command(format!("/give iron_pick 1 {ench}"), |b| {
        b.count("iron_pick") == 1
    })
    .unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .unwrap();
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 挖脚边东侧那格，再让服务端把全部指令结清。
fn dig_first(b: &mut Stepper) {
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
    let at = b.at(1, -1, 0);
    let mut frames = 0;
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 2000, "挖不开");
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        frames += 1;
    }
    b.frame(FrameInput::default());
    b.settle().unwrap();
    b.beats(20).unwrap();
}

/// 服务端认定仍是矿石的格数（`x` 从 1 到 `len`）。
fn left(b: &mut Stepper, len: i32) -> Vec<i32> {
    b.beats(20).unwrap();
    (1..=len)
        .filter(|&x| {
            let at = b.at(x, -1, 0);
            b.game.block(at) != Some(AIR)
        })
        .collect()
}

#[test]
fn vein_chain_takes_connected_ores_up_to_its_limit() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "vein_chain:1");
    for x in 1..=6 {
        b.set([x, -1, 0], "base:ore_iron").unwrap();
    }
    dig_first(b);
    // 一级连锁连同点中的一格最多四格。
    assert_eq!(left(b, 6), vec![5, 6]);
}

#[test]
fn vein_chain_cannot_reach_cells_beyond_the_player() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "vein_chain:3");
    for x in 1..=12 {
        b.set([x, -1, 0], "base:ore_iron").unwrap();
    }
    dig_first(b);
    let left = left(b, 12);
    assert!(!left.contains(&1), "点中的一格要挖掉");
    assert!(left.contains(&12), "十二格外够不着，剩下 {left:?}");
}

#[test]
fn area_work_takes_the_three_by_three_around_the_hit_cell() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "area_work:2");
    let cells: Vec<_> = (0..=2)
        .flat_map(|x| (-1..=1).map(move |z| [x, -1, z]))
        .collect();
    for &cell in &cells {
        b.set(cell, "base:stone").unwrap();
    }
    dig_first(b);
    let rest: Vec<_> = cells
        .iter()
        .filter(|c| {
            let at = b.at(c[0], c[1], c[2]);
            b.game.block(at) != Some(AIR)
        })
        .collect();
    assert!(rest.is_empty(), "三乘三应当全挖掉，剩下 {rest:?}");
}

#[test]
fn sneaking_narrows_area_work_to_one_cell() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "area_work:2");
    for z in -1..=1 {
        b.set([1, -1, z], "base:stone").unwrap();
    }
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
    let at = b.at(1, -1, 0);
    let mut frames = 0;
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 2000, "挖不开");
        b.frame(FrameInput {
            attack_held: true,
            movement: MoveInput {
                sneak: true,
                ..Default::default()
            },
            ..Default::default()
        });
        frames += 1;
    }
    b.settle().unwrap();
    b.beats(20).unwrap();
    for z in [-1, 1] {
        let side = b.at(1, -1, z);
        assert_ne!(b.game.block(side), Some(AIR), "潜行时旁边的格不该挖掉");
    }
}
