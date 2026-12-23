//! 漏斗五个朝向：上面的箱子经漏斗进到出口指着的箱子（#3699）。
use super::moving_kit::reopen;
use crate::kit::{fill, held, run_ms};
use crate::world;

fn hopper(name: &str, spout: [i32; 3], reload: bool) {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = [2, 3, 2];
    let out = [at[0] + spout[0], at[1] + spout[1], at[2] + spout[2]];
    b.set([2, 4, 2], "base:chest").unwrap();
    let from = b.at(2, 4, 2);
    fill(b, from, "iron_ore", 8);
    b.set(out, "base:chest").unwrap();
    b.set(at, name).unwrap();
    if reload {
        run_ms(b, 800);
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 20_000);
    let to = b.at(out[0], out[1], out[2]);
    assert_eq!(held(b, from, "iron_ore"), 0, "{name}");
    assert_eq!(held(b, to, "iron_ore"), 8, "{name} 出口那头");
}

const SPOUTS: [(&str, [i32; 3]); 5] = [
    ("base:hopper", [0, 0, -1]),
    ("base:hopper_east", [1, 0, 0]),
    ("base:hopper_south", [0, 0, 1]),
    ("base:hopper_west", [-1, 0, 0]),
    ("base:hopper_floor", [0, -1, 0]),
];

#[test]
fn hoppers_move_goods_out_of_every_spout() {
    for (name, spout) in SPOUTS {
        hopper(name, spout, false);
    }
}
#[test]
fn reopened_hoppers_move_goods_out_of_every_spout() {
    for (name, spout) in SPOUTS {
        hopper(name, spout, true);
    }
}
