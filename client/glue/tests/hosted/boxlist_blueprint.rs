//! 长方体清单：游戏里框住的方块能导出，清单能读进蓝图。
use super::world;
use mw_world::BlockPos;

#[test]
fn a_built_selection_exports_and_the_list_loads_back() {
    let mut w = world(7);
    let b = &mut w.bench;
    for x in -1..=1 {
        b.set([x, 2, 2], "base:stone").unwrap();
    }
    let corner = |p: BlockPos| [p.x, p.y, p.z];
    let (from, to) = (corner(b.at(-1, 2, 2)), corner(b.at(1, 2, 2)));
    let text = b.game.export_boxlist(from, to).unwrap();
    assert_eq!(text, "= base:stone\n-1 0 0 1 0 0\n");
    let extra = format!("{text}= base:no_such_block\n0 1 0 0 1 0\n");
    let done = b.game.import_boxlist(&extra).unwrap();
    assert!(done.contains('3') && done.contains('1'), "{done}");
    assert!(b
        .game
        .import_boxlist("= base:no_such_block\n0 0 0 0 0 0")
        .is_err());
    assert!(b
        .game
        .import_boxlist("= base:stone\n0 0 0 0 0 0\n300000 0 0 300000 0 0")
        .is_err());
}
