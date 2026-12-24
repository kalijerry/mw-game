//! 整机缺了一角就整台倒下，不经过挖掘的改动也一样（#3980）。
use crate::world;
use mw_world::body::cells_of;
use mw_world::AIR;

#[test]
fn clearing_one_cell_of_a_whole_machine_takes_the_whole_machine() {
    let mut w = world(101);
    let b = &mut w.bench;
    let home = b.at(-4, 1, 2);
    b.set([-4, 1, 2], "base:press_t3").unwrap();
    b.beats(20).unwrap();
    let block = b.game.block(home).unwrap();
    let cells: Vec<_> = cells_of(b.game.registry(), home, block).collect();
    assert!(!cells.is_empty());
    for &cell in &cells {
        b.sync(cell).unwrap();
        assert_eq!(b.game.machine_home(cell), home, "占位格已补齐：{cell:?}");
    }
    b.set([-3, 4, 3], "base:air").unwrap();
    b.until("整台倒下", |b| {
        b.net.tick().unwrap();
        b.game.block(home) == Some(AIR) && cells.iter().all(|&c| b.game.block(c) == Some(AIR))
    })
    .unwrap();
    b.until("退一份整机", |b| {
        b.net.tick().unwrap();
        let dropped = b.game.loose_items().count() > 0;
        dropped || b.count("press_t3") == 1
    })
    .unwrap();
    assert!(b.machine(home).unwrap().is_none(), "服务端不再当它是机器");
}
