//! 区域封存盘：右键封存口把上方的方块收进盘里，换个时候原样放回。
use crate::{creative, right_click, world};
use mw_net_glue::Stepper;
use mw_world::AIR;

/// 封存口。一级盘收它上方 x 1..=4、y 0..=3、z -2..=1 这 4³。
const PORT: [i32; 3] = [3, -1, 0];

const MARKS: [[i32; 3]; 3] = [[1, 0, -2], [4, 3, 1], [3, 2, 0]];

fn block(b: &Stepper, rel: [i32; 3]) -> mw_world::BlockId {
    let pos = b.at(rel[0], rel[1], rel[2]);
    b.game.block(pos).expect("区块已到")
}

fn use_port(b: &mut Stepper) {
    b.aim([3.5, -0.01, 0.5]);
    let near = b.at(PORT[0], PORT[1], PORT[2]);
    right_click(b, near);
    b.beats(5).unwrap();
}

fn sealed(b: &Stepper) -> bool {
    let held = b.inv.held().expect("盘在手上");
    b.items.entry(held, mw_play::REGION_ENTRY).is_some()
}

#[test]
fn a_region_disk_seals_the_cube_above_the_port_and_puts_it_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    for x in 1..=4 {
        for y in 0..=3 {
            for z in -2..=1 {
                b.set([x, y, z], "base:air").unwrap();
            }
        }
    }
    b.set(PORT, "base:vault_spatial_io").unwrap();
    for p in MARKS {
        b.set(p, "base:stone").unwrap();
    }
    b.set([5, 0, 0], "base:stone").unwrap();
    b.hold("vault_disk_region_1", 1).unwrap();
    let stone = b.block_id("base:stone");

    use_port(b);
    assert!(MARKS.iter().all(|&p| block(b, p) == AIR), "区域收空");
    assert_eq!(block(b, [5, 0, 0]), stone, "区域外的方块不动");
    assert!(sealed(b));

    // 放回的位置被占：整体拒绝，一块都不放。
    b.set(MARKS[2], "base:stone").unwrap();
    use_port(b);
    assert_eq!(block(b, MARKS[0]), AIR);
    assert!(sealed(b));
    b.set(MARKS[2], "base:air").unwrap();

    use_port(b);
    assert!(MARKS.iter().all(|&p| block(b, p) == stone), "原样放回");
    assert!(!sealed(b), "盘又空了");
}
