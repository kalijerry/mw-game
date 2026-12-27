//! 光互连机柜的接线规则：跳线有长度上限、可以接力，交换机柜的光口有限。

use mw_mod_datacenter::{DataSite, Halls, Tally, SWITCH_PORTS};
use mw_world::{BlockDef, BlockPos, Registry, WorldEvent, AIR};

const HALL: BlockPos = BlockPos::new(0, 0, 0);

/// 所有机柜在同一间机房里，全都在跑。
struct One {
    starved: bool,
}

impl Halls for One {
    fn hall_of(&self, _: BlockPos) -> Option<BlockPos> {
        Some(HALL)
    }
    fn running(&self, _: BlockPos) -> bool {
        true
    }
    fn starved(&self, _: BlockPos) -> bool {
        self.starved
    }
}

/// 一台交换机柜在原点右侧第 0 格，光互连机柜放在 `at` 这些 x 坐标上。
fn room(at: &[i32], starved: bool) -> Tally {
    let mut reg = Registry::new();
    let mut id = |name: &str| reg.register(BlockDef::solid(name, 0)).unwrap();
    let ids = [id("base:switch"), id("base:rack"), id("base:optical")];
    let mut site = DataSite::new(&reg, "switch", "rack", "optical");
    let put = |x: i32, new| WorldEvent::BlockChanged {
        pos: BlockPos::new(x.into(), 0, 0),
        old: AIR,
        new,
    };
    let mut events = vec![put(0, ids[0])];
    events.extend(at.iter().map(|&x| put(x, ids[2])));
    site.apply(&events);
    site.tallies(&One { starved })[&HALL]
}

#[test]
fn a_rack_out_of_reach_counts_as_an_ordinary_one() {
    let t = room(&[5], false);
    assert_eq!((t.optical, t.linked, t.units), (1, 0, 2));
}

#[test]
fn linked_racks_relay_the_fiber_onward() {
    let t = room(&[4, 8, 12, 17], false);
    assert_eq!((t.optical, t.linked, t.units, t.slots), (4, 3, 20, 1));
    assert_eq!(room(&[4, 8, 12, 17], true).units, 10);
}

#[test]
fn one_switch_has_a_limited_number_of_ports() {
    let at: Vec<i32> = (1..=10).collect();
    let t = room(&at, false);
    assert_eq!(t.linked as usize, SWITCH_PORTS);
    assert_eq!(t.units, 8 * 6 + 2 * 2);
}
