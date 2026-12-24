//! 额外维度：钉了认不得的生成器开不了服；装着东西的箱子和主世界一样不能盖掉。
use crate::view;
use mw_net_glue::{Stepper, Window};
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_save::manage::set_record;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use std::path::PathBuf;

const NETHER: &str = "base:nether";

/// 超平坦主世界外加一个按 `preset` 生成的下层维度。
fn two_dimensions(preset: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    let [x, y, z] = create_world_with(&dir, &spec).unwrap();
    let spawn = format!("{x} {y} {z}");
    for (key, value) in [
        ("dimensions", NETHER),
        ("dim.base-nether.generator.version", "1"),
        ("dim.base-nether.generator.preset", preset),
        ("dim.base-nether.spawn", spawn.as_str()),
    ] {
        set_record(&dir, key, value).unwrap();
    }
    (tmp, dir)
}

fn quick(region: Region, slot: usize) -> SlotOp {
    SlotOp {
        region,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    }
}

#[test]
fn a_dimension_pinned_to_an_unknown_generator_refuses_to_open() {
    let (_tmp, dir) = two_dimensions("nope");
    assert!(Stepper::open(&dir, view()).is_err());
}

#[test]
fn a_filled_chest_in_an_outer_dimension_refuses_to_be_overwritten() {
    let (_tmp, dir) = two_dimensions("flat");
    let mut b = Stepper::open(&dir, view()).unwrap();
    let seen = b.net.replies.len();
    b.command(format!("/dim {NETHER}"), |b| b.net.replies.len() > seen)
        .unwrap();
    b.until("换到下层", |b| {
        b.game.active_dimension().as_str() == NETHER && b.game.landed()
    })
    .unwrap();
    b.beats(5).unwrap();
    b.hold("cobble", 8).unwrap();
    // 下层的地面比出生点记录高一格。
    b.set([1, 1, 0], "base:chest").unwrap();
    let chest = b.at(1, 1, 0);
    let window = Window::Container([chest.x, chest.y, chest.z]);
    b.slots(window, &[quick(Region::Player, 0)]).unwrap();
    b.until("放进箱子", |b| b.count("cobble") < 8).unwrap();

    let seen = b.net.replies.len();
    let line = format!("/setblock {} {} {} base:air", chest.x, chest.y, chest.z);
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    assert!(!b.net.replies.last().unwrap().0, "非空容器不应被换掉");
    b.sync(chest).unwrap();
    assert_eq!(b.game.block(chest), Some(b.block_id("base:chest")));
}
