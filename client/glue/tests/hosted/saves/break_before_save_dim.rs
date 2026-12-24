//! 额外维度里刚拆掉东西就存盘，同样一件不少、一件不多（原单机用例，#3351）。
use super::break_before_save::ore_left_in;
use crate::view;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_save::manage::set_record;

const NETHER: &str = "base:nether";

fn ore_left(victim: usize, reopen: bool) -> u32 {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(7)
    };
    let [x, y, z] = create_world_with(&dir, &spec).unwrap();
    let spawn = format!("{x} {y} {z}");
    for (key, value) in [
        ("dimensions", NETHER),
        ("dim.base-nether.generator.version", "1"),
        ("dim.base-nether.generator.preset", "flat"),
        ("dim.base-nether.spawn", spawn.as_str()),
    ] {
        set_record(&dir, key, value).unwrap();
    }
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.command(format!("/dim {NETHER}"), |b| {
        b.game.active_dimension().as_str() == NETHER && b.game.landed()
    })
    .unwrap();
    b.level().unwrap();
    b.beats(40).unwrap();
    ore_left_in(b, &dir, victim, reopen)
}

#[test]
fn it_holds_in_an_extra_dimension_too() {
    for victim in [0, 3] {
        assert_eq!(
            [ore_left(victim, false), ore_left(victim, true)],
            [20, 20],
            "拆第 {victim} 格"
        );
    }
}
