//! 分拣管两个出口各设名单，货按名单分开走完（#3699）。
use super::machine_kit::{order, CONFIGURE};
use super::moving_kit::reopen;
use crate::kit::{fill, held, run_ms};
use crate::world;

fn sorter(reload: bool) {
    let mut w = world(7);
    let b = &mut w.bench;
    let parts: [([i32; 3], &str); 7] = [
        ([-2, 2, 2], "chest"),
        ([-1, 2, 2], "pipe_t0"),
        ([0, 2, 2], "pipe_sorter"),
        ([1, 2, 2], "pipe_t0"),
        ([2, 2, 2], "chest"),
        ([0, 2, 3], "pipe_t0"),
        ([0, 2, 4], "chest"),
    ];
    for (rel, name) in parts {
        b.set(rel, &format!("base:{name}")).unwrap();
    }
    b.beats(5).unwrap();
    let junction = b.at(0, 2, 2);
    order(b, junction, CONFIGURE, "list:0:copper_ore", 1);
    order(b, junction, CONFIGURE, "list:1:iron_ore", 1);
    let (from, east, south) = (b.at(-2, 2, 2), b.at(2, 2, 2), b.at(0, 2, 4));
    fill(b, from, "copper_ore", 8);
    fill(b, from, "iron_ore", 8);
    if reload {
        run_ms(b, 2_000);
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 120_000);
    assert_eq!(held(b, from, "copper_ore") + held(b, from, "iron_ore"), 0);
    let got = [east, south].map(|at| (held(b, at, "copper_ore"), held(b, at, "iron_ore")));
    // 出口序号跟树里的先后走；要求是一头只收铜、另一头只收铁。
    assert!(
        got == [(8, 0), (0, 8)] || got == [(0, 8), (8, 0)],
        "两个箱子应当各收一种：{got:?}"
    );
}

#[test]
fn a_sorter_sends_each_kind_out_of_its_own_exit() {
    sorter(false);
}
#[test]
fn a_reopened_sorter_keeps_its_lists() {
    sorter(true);
}
