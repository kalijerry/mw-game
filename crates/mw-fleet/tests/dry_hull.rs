//! 船舱里哪些格子不该看到船外的水。
mod common;

use common::Yard;
use mw_fleet::dry_cells;
use mw_world::{coord, BlockPos, BlockRegistry, AIR};

/// 外面 5×3×5 的木壳，上面敞着，舱底正中放一台发动机。
fn boat(put: &mut dyn FnMut([i32; 3], &str)) {
    for x in 0..5 {
        for z in 0..5 {
            let edge = x == 0 || x == 4 || z == 0 || z == 4;
            for y in 0..if edge { 3 } else { 1 } {
                put([x, y, z], "base:planks");
            }
        }
    }
    put([2, 1, 2], "base:vehicle_engine");
}

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

#[test]
fn the_hold_and_what_stands_in_it_are_dry_until_the_hull_is_holed() {
    let mut y = Yard::new();
    let key = y.spaces.create(None);
    let space = y.spaces.get_mut(key).unwrap();
    boat(&mut |c, name| {
        space.set(at(c), y.registry.lookup(name).unwrap());
    });
    let dry = dry_cells(space, &y.catalog);
    // 舱里 3×3×2 格，连发动机那格；船壳和船外都不算。
    let hold =
        |c: &[i32; 3]| (1..4).contains(&c[0]) && (1..3).contains(&c[1]) && (1..4).contains(&c[2]);
    assert_eq!(dry.len(), 18, "{dry:?}");
    assert!(dry.iter().all(hold), "{dry:?}");

    let before = space.snapshot();
    assert!(before.same(&space.snapshot()));
    space.set(at([0, 1, 2]), AIR);
    assert!(!before.same(&space.snapshot()), "拆过方块要重算");
    let dry = dry_cells(space, &y.catalog);
    assert!(dry.is_empty(), "洞和舱底一样低，全会进水：{dry:?}");
}
