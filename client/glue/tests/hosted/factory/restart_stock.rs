//! 拆东西、重开以后存量一件不多一件不少（原 `mw-play` 单机宿主用例搬来）。
use super::machine_kit::{order, CONFIGURE};
use crate::kit::{fill, held, run_ms};
use crate::{view, world, World};
use mw_net_glue::Stepper;

/// 地上某种物品的总数。
fn ground(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).expect(key);
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

#[test]
fn breaking_a_pipe_line_mid_transit_loses_and_copies_nothing() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    let names = ["chest", "pipe_t0", "pipe_t0", "chest"];
    for (k, name) in (-2..).zip(names) {
        b.set([k, 2, 2], &format!("base:{name}")).unwrap();
    }
    b.beats(5).unwrap();
    for k in [-1, 0] {
        let cell = b.at(k, 2, 2);
        order(&mut b, cell, CONFIGURE, "arrow:0", 1);
    }
    let (from, to) = (b.at(-2, 2, 2), b.at(1, 2, 2));
    fill(&mut b, from, "iron_ore", 16);
    run_ms(&mut b, 1_500);
    let left = held(&mut b, from, "iron_ore") + held(&mut b, to, "iron_ore");
    assert!(left < 16, "得有东西在路上才算数：两头还有 {left}");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(5).unwrap();
    for k in [-1, 0] {
        b.set([k, 2, 2], "base:air").unwrap();
    }
    run_ms(&mut b, 6_000);
    let total = |b: &mut Stepper| {
        held(b, from, "iron_ore")
            + held(b, to, "iron_ore")
            + ground(b, "iron_ore")
            + b.count("iron_ore")
    };
    assert_eq!(total(&mut b), 16);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(40).unwrap();
    assert_eq!(total(&mut b), 16, "重开以后路上那几件还在，也只有一份");
}

#[test]
fn survival_recovers_and_replaces_every_kiln_part() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("iron_pick", 1).unwrap();
    for name in ["base:kiln_ctrl", "base:kiln_brick", "base:kiln_port"] {
        let key = name.strip_prefix("base:").unwrap();
        let item = b.items.id(key).unwrap();
        let block = b.block_id(name);
        assert_eq!(b.game.bindings().block_of(item), Some(block), "{name}");
        b.set([0, 0, -2], name).unwrap();
        b.aim([0.5, 0.5, -1.5]);
        b.dig([0, 0, -2]).unwrap();
        b.beats_until(key, 200, |b| b.count(key) + ground(b, key) == 1)
            .unwrap();
    }
}
