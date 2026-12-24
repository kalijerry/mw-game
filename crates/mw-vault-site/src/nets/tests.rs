//! `nets` 的测试。

use super::*;
use mw_world::Coord;

#[test]
fn only_a_few_disconnected_networks_keep_their_index() {
    let mut racks = Racks::new();
    let list = |x: Coord| -> RackList { [BlockPos::new(x, 0, 0)].into() };
    for x in 0..20 {
        let mut d = Store::disk(Medium::Item, 1).unwrap();
        d.insert(1, 5);
        racks.insert(BlockPos::new(x, 0, 0), 0, d).unwrap();
        assert!(racks.net(&list(x)).is_some());
        racks.retarget([list(x)].iter());
    }
    assert_eq!(racks.nets.views.len(), IDLE_KEPT + 1);
    assert_eq!(racks.nets.by_rack.len(), IDLE_KEPT + 1);
    // 断开期间盘有变化，接回后沿用的索引仍然正确。
    racks.eject(BlockPos::new(17, 0, 0), 0);
    let before = racks.nets.next;
    racks.retarget([list(17)].iter());
    assert_eq!(racks.net(&list(17)).unwrap().total(Medium::Item, 1), 0);
    assert_eq!(racks.nets.next, before, "没有重建");
}
