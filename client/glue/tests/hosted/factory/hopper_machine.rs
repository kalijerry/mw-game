//! 铁器时代的单点自动：箱子、漏斗、粉碎机、漏斗、箱子竖着叠，旁边一座风机直接带动，不用管道和电缆。
use crate::kit::{fill, held, run_ms};
use crate::{world, World};
use mw_world::BlockPos;

struct Tower {
    input: BlockPos,
    feed: BlockPos,
    drain: BlockPos,
    output: BlockPos,
}

fn build(machine: &str, material: &str, power: bool) -> (World, Tower) {
    let mut w = world(7);
    let b = &mut w.bench;
    let tower = Tower {
        input: b.at(2, 5, 0),
        feed: b.at(2, 4, 0),
        drain: b.at(2, 2, 0),
        output: b.at(2, 1, 0),
    };
    // 先放原料箱装料，再往下搭：视线被挡住的箱子服务端不让碰。
    b.set([2, 5, 0], "base:chest").unwrap();
    fill(b, tower.input, material, 8);
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 3, 0], machine).unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    if power {
        b.set([3, 3, 0], "base:wind_hub").unwrap();
    }
    (w, tower)
}

#[test]
fn hoppers_feed_and_empty_a_driven_crusher() {
    let (mut w, t) = build("base:crusher", "iron_ore", true);
    let b = &mut w.bench;
    run_ms(b, 120_000);
    assert_eq!(held(b, t.input, "iron_ore"), 0);
    assert_eq!(held(b, t.feed, "iron_ore"), 0);
    assert_eq!(held(b, t.drain, "iron_dust"), 0);
    assert_eq!(held(b, t.output, "iron_dust"), 12, "8 矿出 12 粉");
}

#[test]
fn an_undriven_crusher_takes_ore_but_makes_nothing() {
    let (mut w, t) = build("base:crusher", "iron_ore", false);
    let b = &mut w.bench;
    run_ms(b, 20_000);
    assert_eq!(held(b, t.input, "iron_ore"), 0, "矿进了机器");
    assert_eq!(held(b, t.output, "iron_dust"), 0);
    assert!(!b.game.line_running());
}

#[test]
fn a_hopper_fed_line_shows_as_running() {
    let (mut w, _) = build("base:crusher", "iron_ore", true);
    let b = &mut w.bench;
    assert!(!b.game.line_running(), "还没出货");
    b.beats_until("产线动起来", 2_000, |b| b.game.line_running())
        .unwrap();
    run_ms(b, 112_000);
    assert!(!b.game.line_running(), "料用完就停了");
}

#[test]
fn hoppers_feed_and_empty_an_unpowered_composter() {
    let (mut w, t) = build("base:composter", "fiber", false);
    let b = &mut w.bench;
    run_ms(b, 6_000);
    assert_eq!(held(b, t.output, "fertilizer"), 0, "尚未腐熟");
    run_ms(b, 30_000);
    assert_eq!(held(b, t.input, "fiber"), 0);
    assert_eq!(held(b, t.feed, "fiber"), 0);
    assert_eq!(held(b, t.drain, "fertilizer"), 0);
    assert_eq!(held(b, t.output, "fertilizer"), 2, "八份纤维应出两份肥料");
}
