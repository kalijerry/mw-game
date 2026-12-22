use mw_circuit::names::*;
use mw_circuit::{activate, settle, Holds, BUTTON_MS, SIGNAL_RANGE};
use mw_world::BlockPos;
use std::collections::BTreeMap;

#[derive(Default)]
struct Grid(BTreeMap<BlockPos, String>);

impl Grid {
    fn put(&mut self, x: i32, y: i32, z: i32, name: &str) -> BlockPos {
        let at = BlockPos::new(x, y, z);
        self.0.insert(at, name.to_owned());
        at
    }

    fn run(&mut self, seeds: &[BlockPos]) -> usize {
        let writes = settle(&|p| self.0.get(&p).cloned(), seeds);
        for &(p, n) in &writes {
            self.0.insert(p, n.to_owned());
        }
        writes.len()
    }

    fn at(&self, x: i32) -> &str {
        &self.0[&BlockPos::new(x, 0, 0)]
    }
}

/// 拉杆在 0，线从 1 铺到 `len`，末端再接一盏灯。
fn line(len: i32) -> (Grid, BlockPos) {
    let mut g = Grid::default();
    let lever = g.put(0, 0, 0, LEVER);
    for x in 1..=len {
        g.put(x, 0, 0, WIRE);
    }
    g.put(len + 1, 0, 0, LAMP);
    (g, lever)
}

#[test]
fn lever_drives_wire_and_lamp_both_ways() {
    let (mut g, lever) = line(5);
    g.put(0, 0, 0, activate(LEVER).unwrap().next);
    g.run(&[lever]);
    assert_eq!((g.at(5), g.at(6)), (WIRE_ON, LAMP_ON));
    assert_eq!(g.run(&[lever]), 0, "重算没有变化时不写");
    g.put(0, 0, 0, LEVER);
    g.run(&[lever]);
    assert_eq!((g.at(1), g.at(6)), (WIRE, LAMP));
}

#[test]
fn signal_stops_at_range_and_cutting_darkens_far_side() {
    let range = i32::from(SIGNAL_RANGE);
    let (mut g, lever) = line(range + 2);
    g.put(0, 0, 0, LEVER_ON);
    g.run(&[lever]);
    assert_eq!((g.at(range), g.at(range + 1)), (WIRE_ON, WIRE));
    assert_eq!(g.at(range + 3), LAMP);
    let cut = BlockPos::new(3, 0, 0);
    g.0.remove(&cut);
    g.run(&[cut]);
    assert_eq!((g.at(2), g.at(4), g.at(range)), (WIRE_ON, WIRE, WIRE));
}

#[test]
fn removing_one_of_two_sources_keeps_power() {
    let (mut g, lever) = line(4);
    g.put(0, 0, 0, LEVER_ON);
    let other = g.put(2, 0, 1, LEVER_ON);
    g.run(&[lever, other]);
    g.0.remove(&lever);
    g.run(&[lever]);
    assert_eq!((g.at(1), g.at(5)), (WIRE_ON, LAMP_ON));
}

#[test]
fn wire_climbs_one_step_and_opens_both_door_halves() {
    let mut g = Grid::default();
    let lever = g.put(0, 0, 0, LEVER_ON);
    g.put(1, 0, 0, WIRE);
    g.put(2, 1, 0, WIRE);
    let lower = g.put(3, 1, 0, mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED);
    let upper = g.put(3, 2, 0, mw_sandbox::doors::WOODEN_DOOR_UPPER_CLOSED);
    g.run(&[lever]);
    assert_eq!(g.0[&lower], mw_sandbox::doors::WOODEN_DOOR_LOWER_OPEN);
    assert_eq!(g.0[&upper], mw_sandbox::doors::WOODEN_DOOR_UPPER_OPEN);
    g.0.remove(&lever);
    g.run(&[lever]);
    assert_eq!(g.0[&upper], mw_sandbox::doors::WOODEN_DOOR_UPPER_CLOSED);
}

#[test]
fn button_releases_and_plate_follows_feet() {
    let mut g = Grid::default();
    let button = g.put(0, 0, 0, BUTTON_ON);
    let plate = g.put(5, 0, 0, PLATE);
    let mut holds = Holds::default();
    holds.press(button, 100);
    let read = |g: &Grid, holds: &mut Holds, feet: &[BlockPos], now| {
        holds.step(&|p| g.0.get(&p).cloned(), feet, now)
    };
    let w = read(&g, &mut holds, &[plate], 100);
    assert_eq!(w, vec![(plate, PLATE_ON)]);
    g.put(5, 0, 0, PLATE_ON);
    assert!(read(&g, &mut holds, &[plate], 500).is_empty());
    let w = read(&g, &mut holds, &[], 100 + BUTTON_MS);
    assert_eq!(w, vec![(button, BUTTON), (plate, PLATE)]);
    assert!(holds.is_empty());
}
