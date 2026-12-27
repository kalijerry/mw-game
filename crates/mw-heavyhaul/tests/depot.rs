use std::collections::BTreeMap;

use mw_heavyhaul::{Cell, Depot, Mode, Pos, Stall, YardIo, JOBS, ROAD_BRIDGE};

#[derive(Default)]
struct Store {
    held: BTreeMap<String, u32>,
    out: BTreeMap<String, u32>,
}

impl YardIo for Store {
    fn stock(&mut self, _: Pos, key: &str) -> u32 {
        self.held.get(key).copied().unwrap_or(0)
    }
    fn take(&mut self, _: Pos, key: &str, n: u32) {
        *self.held.get_mut(key).unwrap() -= n;
    }
    fn deliver(&mut self, _: Pos, items: &[(&str, u32)]) -> bool {
        for &(key, n) in items {
            *self.out.entry(key.to_owned()).or_default() += n;
        }
        true
    }
}

const YARD: Pos = [0, 10, 0];
const PAD: Pos = [41, 10, 0];

/// 一条 `width` 格宽、40 格长的直路，两头是发运场和就位座，旁边一台大吊机。
fn road(width: i64) -> Depot {
    let mut depot = Depot::default();
    depot.add_yard(YARD);
    depot.add_pad(PAD);
    depot.add_crane([41, 10, 6], 1);
    let cell = Cell {
        mode: Mode::Road,
        clearance: None,
        bridge: None,
    };
    for x in 1..=40 {
        for z in 0..width {
            depot.grid_mut().set([x, 10, z], Some(cell));
        }
    }
    depot
}

fn stocked(job: usize, carrier: &str) -> Store {
    let mut store = Store::default();
    for &(key, n) in JOBS[job].inputs {
        store.held.insert(key.into(), n);
    }
    store.held.insert(carrier.into(), 1);
    store
}

fn stall(depot: &Depot) -> Option<Stall> {
    depot.view(YARD).unwrap().stall
}

#[test]
fn a_transformer_rides_a_wide_road_to_the_pad() {
    let mut depot = road(3);
    let mut store = stocked(0, "haul_flatbed");
    depot.advance(1_000, &mut store);
    let run = depot.view(YARD).unwrap().run.expect("sets off");
    // 40 格路，每分钟 120 格：单程 20 秒，往返 40 秒加起吊 30 秒。
    assert_eq!(run.total, 70_000);
    depot.advance(70_000, &mut store);
    assert_eq!(store.out["transformer_t4"], 4);
    assert_eq!(depot.take_done().len(), 1);
}

#[test]
fn one_narrow_cell_stops_the_load_and_is_named() {
    let mut depot = road(3);
    for z in 1..3 {
        depot.grid_mut().set([20, 10, z], None);
    }
    depot.advance(1_000, &mut stocked(0, "haul_flatbed"));
    let Some(Stall::Blocked(why, at)) = stall(&depot) else {
        panic!("{:?}", stall(&depot));
    };
    assert_eq!((why.need, why.have), (3, 1));
    assert_eq!(at, Some([20, 10, 0]));
}

#[test]
fn a_weak_bridge_is_crossed_in_two_halves_with_jigs_on_site() {
    let mut depot = road(3);
    let bridge = Cell {
        mode: Mode::Road,
        clearance: None,
        bridge: Some(ROAD_BRIDGE),
    };
    for z in 0..3 {
        depot.grid_mut().set([20, 10, z], Some(bridge));
    }
    let mut store = stocked(0, "haul_flatbed");
    depot.advance(1_000, &mut store);
    assert!(matches!(stall(&depot), Some(Stall::Blocked(..))));
    // 拆两段：24 吨加车重 12 吨，过得了 40 吨的桥。
    depot.set_parts(YARD, 2);
    store.held.insert("haul_cradle".into(), 2);
    depot.advance(1_000, &mut store);
    assert_eq!(stall(&depot), Some(Stall::NoJig(3, 0)));
    for x in 0..3 {
        depot.add_jig([38 + x, 10, 4]);
    }
    depot.advance(1_000, &mut store);
    let run = depot.view(YARD).unwrap().run.expect("sets off");
    assert_eq!(run.total, (2 * 70 + 240) * 1000);
    depot.advance(run.total, &mut store);
    assert_eq!(store.out["haul_cradle"], 2);
}

#[test]
fn saving_mid_trip_keeps_the_load_and_step_size_does_not_matter() {
    let mut a = road(3);
    let mut sa = stocked(0, "haul_flatbed");
    a.advance(1_000, &mut sa);
    a.advance(30_000, &mut sa);
    let mut b = Depot::load(&a.save()).unwrap();
    let mut sb = Store::default();
    for _ in 0..400 {
        b.advance(100, &mut sb);
    }
    a.advance(40_000, &mut sa);
    assert_eq!(sa.out, sb.out);
    assert_eq!(b.view(YARD), a.view(YARD));
}
