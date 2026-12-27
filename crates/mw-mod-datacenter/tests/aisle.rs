//! 机柜排位：留过道、网线不过长的摆法拿满算力，挤成一坨或放太远的减半。

use mw_mod_datacenter::{DataSite, Halls, Tally, CABLE_REACH};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, WorldEvent, AIR};

struct One;

impl Halls for One {
    fn hall_of(&self, _: BlockPos) -> Option<BlockPos> {
        Some(BlockPos::new(0, 0, 0))
    }
    fn running(&self, _: BlockPos) -> bool {
        true
    }
    fn starved(&self, _: BlockPos) -> bool {
        false
    }
}

/// 交换机柜在原点，机柜放在这些 (x, z) 上。
fn room(racks: &[(i64, i64)]) -> Tally {
    let mut reg = Registry::new();
    let mut id = |name: &str| reg.register(BlockDef::solid(name, 0)).unwrap();
    let (switch, rack) = (id("base:switch"), id("base:rack"));
    let mut site = DataSite::new(&reg, "switch", "rack", "optical");
    let put = |x, z, new| WorldEvent::BlockChanged {
        pos: BlockPos::new(x, 0, z),
        old: AIR,
        new,
    };
    let mut events = vec![put(0, 0, switch)];
    events.extend(racks.iter().map(|&(x, z)| put(x, z, rack)));
    site.apply(&events);
    site.tallies(&One)[&BlockPos::new(0, 0, 0)]
}

#[test]
fn rows_with_an_aisle_between_them_beat_a_packed_block() {
    let spaced: Vec<(i64, i64)> = (2..5).flat_map(|x| [(x, 2), (x, 4)]).collect();
    let packed: Vec<(i64, i64)> = (2..5).flat_map(|x| [(x, 2), (x, 3)]).collect();
    let (good, bad) = (room(&spaced), room(&packed));
    assert_eq!((good.running, good.throttled, good.units), (6, 0, 12));
    // 中间那一列两台各挨着三台，只给一半。
    assert_eq!((bad.running, bad.throttled, bad.units), (6, 2, 10));
}

#[test]
fn a_rack_past_the_cable_reach_runs_at_half() {
    let reach = CABLE_REACH as i64;
    assert_eq!(room(&[(reach, 0)]).units, 2);
    let far = room(&[(reach + 1, 0)]);
    assert_eq!((far.throttled, far.units), (1, 1));
}

#[test]
fn a_scheduling_rack_trades_compute_for_order_lanes() {
    let mut reg = Registry::new();
    let mut id = |name: &str| reg.register(BlockDef::solid(name, 0)).unwrap();
    let ids = [id("base:switch"), id("base:rack"), id("base:sched")];
    let room = |kind: BlockId| {
        let mut site = DataSite::new(&reg, "switch", "rack", "optical").also_sched(&reg, "sched");
        let put = |x, new| WorldEvent::BlockChanged {
            pos: BlockPos::new(x, 0, 0),
            old: AIR,
            new,
        };
        let mut events = vec![put(0, ids[0])];
        events.extend([2, 4, 6, 8].map(|x| put(x, kind)));
        site.apply(&events);
        let mut back = DataSite::new(&reg, "switch", "rack", "optical").also_sched(&reg, "sched");
        back.load(&site.save()).unwrap();
        back.tallies(&One)[&BlockPos::new(0, 0, 0)]
    };
    let (plain, sched) = (room(ids[1]), room(ids[2]));
    assert_eq!((plain.units, plain.slots, plain.sched), (8, 1, 0));
    assert_eq!((sched.units, sched.slots, sched.sched), (4, 4, 4));
}
