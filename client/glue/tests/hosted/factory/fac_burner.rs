//! 小型发生器：从贴着的箱子取料，经线缆给析谐炉供电；两台同种挨着各减半，隔开才叠加。
use super::fac_kit::{act, fill_box, give, row, INSERT};
use crate::kit::{fill, held, run_ms};
use crate::world;
use mw_net_glue::Stepper;

/// 放一只装着 32 份采石粉的箱子。
fn fuel_chest(b: &mut Stepper, rel: [i32; 3]) {
    b.set(rel, "base:chest").unwrap();
    let at = b.at(rel[0], rel[1], rel[2]);
    fill(b, at, "stone_powder", 32);
}

#[test]
fn a_chest_fed_burner_powers_the_furnace() {
    let mut w = world(945);
    let b = &mut w.bench;
    // 整套摆在脚前，保证每只箱子都够得着。
    fill_box(b, [-2, 2], [-1, -1], [1, 4], "base:stone");
    fill_box(b, [-2, 2], [0, 1], [1, 4], "base:air");
    let p = b.at(-2, 0, 1);
    let burner = b.at(-2, 0, 3);
    let chest = b.at(-2, 0, 4);
    b.set([-2, 0, 1], "base:essence_furnace").unwrap();
    b.set([-2, 0, 2], "base:cable").unwrap();
    b.set([-2, 0, 3], "base:ash_burner").unwrap();
    fuel_chest(b, [-2, 0, 4]);
    run_ms(b, 500);
    give(b, "log", 3);
    act(b, p, INSERT, "log", 3);
    run_ms(b, 10_000);
    // 一台灰渣炉每秒 8，析谐炉要 10：带不动。
    assert_eq!(row(b, p, "furnace").as_deref(), Some("no_power"));
    assert_eq!(row(b, burner, "gen_output").as_deref(), Some("8"));
    assert!(held(b, chest, "stone_powder") < 32, "燃料应从箱子取走");

    // 3 格内再放一台同种：两台各减半，合计仍是 8。
    for x in -1..=2 {
        b.set([x, 0, 2], "base:cable").unwrap();
    }
    b.set([0, 0, 3], "base:ash_burner").unwrap();
    fuel_chest(b, [0, 0, 4]);
    run_ms(b, 10_000);
    assert_eq!(row(b, p, "furnace").as_deref(), Some("no_power"));

    // 挪到 4 格外：各 8，合计 16，析得动。
    b.set([0, 0, 3], "base:air").unwrap();
    b.set([2, 0, 3], "base:ash_burner").unwrap();
    run_ms(b, 250);
    fuel_chest(b, [2, 0, 4]);
    run_ms(b, 30_000);
    assert_eq!(row(b, p, "furnace").as_deref(), Some("idle"));
}
