//! 元胞阵：活格是真方块，按代生死写回世界，成熟后给析谐炉供电。
use super::flower_kit::{act, fill_box, give, row, INSERT};
use crate::kit::run_ms;
use crate::world;
use mw_net_glue::Stepper;

/// 元胞平面上相对阵心的一格。
const fn cell(x: i32, z: i32) -> [i32; 3] {
    [x, 4, z]
}

fn alive(b: &Stepper, x: i32, z: i32) -> bool {
    let [x, y, z] = cell(x, z);
    b.game.block(b.at(x, y, z)) == Some(b.block_id("base:lattice_cell"))
}

#[test]
fn cells_live_die_and_power_a_furnace() {
    let mut w = world(946);
    let b = &mut w.bench;
    fill_box(b, [-6, 6], [3, 4], [-6, 6], "base:air");
    b.set([0, 3, 0], "base:lattice_core").unwrap();
    b.set([1, 3, 0], "base:cable").unwrap();
    b.set([2, 3, 0], "base:essence_furnace").unwrap();
    let (core, furnace) = (b.at(0, 3, 0), b.at(2, 3, 0));
    // 一个静物（2×2）和一个摆动物（三连）。
    for (x, z) in [
        (-4, -4),
        (-3, -4),
        (-4, -3),
        (-3, -3),
        (2, 3),
        (3, 3),
        (4, 3),
    ] {
        b.set(cell(x, z), "base:lattice_cell").unwrap();
    }
    // 一代 5 秒，起点随游戏时间：等到第一代走完，摆动物竖起来。
    for _ in 0..80 {
        run_ms(b, 100);
        if row(b, core, "lattice_gen").as_deref() == Some("1") {
            break;
        }
    }
    run_ms(b, 200);
    assert_eq!(row(b, core, "lattice_gen").as_deref(), Some("1"));
    b.sync(b.at(3, 4, 3)).unwrap();
    b.sync(b.at(-4, 4, -4)).unwrap();
    assert!(alive(b, 3, 2) && alive(b, 3, 4));
    assert!(!alive(b, 2, 3) && !alive(b, 4, 3));
    assert!(alive(b, -4, -4));

    // 静物满 5 代后产能。
    run_ms(b, 25_000);
    assert_eq!(row(b, core, "lattice_mature").as_deref(), Some("5"));
    give(b, "log", 3);
    act(b, furnace, INSERT, "log", 3);
    run_ms(b, 2000);
    assert_ne!(row(b, furnace, "furnace").as_deref(), Some("no_power"));
}
