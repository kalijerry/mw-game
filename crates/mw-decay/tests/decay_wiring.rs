//! Cross-module wiring tests for `mw-decay` (`table`, `cell`, `line`, `mw_coord::Coord`).

use mw_coord::Coord;
use mw_decay::cell::{FIX_SECS, LATCH_CAP, LATCH_RELEASE, LATCH_SLOW, SPLIT_SECS};
use mw_decay::{
    Batch, Cell, Goods, Kind, Line, Nuclide, Run, Site, Supply, Thickness, PER_ITEM, UNIT,
};

const ITEM_MILLIS: u64 = PER_ITEM * UNIT;
const FAR_NEG: Coord = -(1_i64 << 40);
const FAR_POS: Coord = 1_i64 << 42;
const TARGET_SITE: Site = [FAR_NEG, 0, FAR_POS];
const SPLIT_SITE: Site = [FAR_NEG + 10, 0, FAR_POS];
const LATCH_SITE: Site = [FAR_NEG + 20, 0, FAR_POS];
const FIX_SITE: Site = [FAR_NEG + 30, 0, FAR_POS];

fn full_supply(target: Thickness, coolers: u8) -> Supply {
    Supply {
        powered: true,
        beam: true,
        coolers,
        target: Some(target),
        neutrons: true,
    }
}

fn make_line(run: Run, pick: Nuclide) -> Line {
    let mut line = Line::default();
    for (at, kind) in [
        (TARGET_SITE, Kind::Target),
        (SPLIT_SITE, Kind::Splitter),
        (LATCH_SITE, Kind::Latch),
        (FIX_SITE, Kind::Fixer),
    ] {
        let mut cell = Cell::new(kind);
        (cell.run, cell.pick) = (run, pick);
        line.cells.insert(at, cell);
    }
    line
}

fn stored_total(line: &Line) -> u64 {
    let in_cells: u64 = line
        .cells
        .values()
        .map(|c| c.batch.total() + c.ready.total() + c.tray.total() + c.island)
        .sum();
    let in_flights: u64 = line.flights.iter().map(|f| f.batch.total()).sum();
    in_cells + in_flights
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Ledger {
    injected: u64,
    island_items: u64,
    long_items: u64,
    shards_items: u64,
    targets_used: u64,
    targets_spent: u64,
}

impl Ledger {
    fn delivered_millis(&self) -> u64 {
        (self.island_items + self.long_items + self.shards_items) * ITEM_MILLIS
    }

    fn record(&mut self, goods: Goods) {
        match goods {
            Goods::UseTarget(_) => self.targets_used += 1,
            Goods::SpentTarget(_) => self.targets_spent += 1,
            Goods::UseNeutrons => {}
            Goods::Island(n) => self.island_items += u64::from(n),
            Goods::Long(n) => self.long_items += u64::from(n),
            Goods::Shards(n) => self.shards_items += u64::from(n),
        }
    }
}

#[test]
fn line_conserves_material_with_far_coords_and_outages() {
    let mut line = make_line(Run::Middle, Nuclide::Passing);
    let mut ledger = Ledger::default();
    let target = Thickness::Medium;
    for sec in 1..=1_200_u64 {
        let coolers = target.coolers() - u8::from(sec % 2 == 1);
        let supply = Supply {
            powered: !(200..260).contains(&sec),
            beam: !(400..440).contains(&sec),
            coolers,
            target: Some(target),
            neutrons: true,
        };
        let before = stored_total(&line);
        let mut delivered = 0_u64;
        line.second(
            sec,
            |_| supply,
            |_, _| Some(2),
            |_, g| {
                if let Goods::Island(n) | Goods::Long(n) | Goods::Shards(n) = g {
                    delivered += u64::from(n) * ITEM_MILLIS;
                }
                ledger.record(g);
            },
        );
        let after = stored_total(&line);
        ledger.injected += (after + delivered) - before;
        assert_eq!(
            ledger.injected,
            ledger.delivered_millis() + after,
            "sec {sec}"
        );
    }
    assert!(ledger.targets_used > 0 && ledger.targets_used >= ledger.targets_spent);
    assert!(ledger.island_items > 0 && (ledger.long_items > 0 || ledger.shards_items > 0));
}

#[test]
fn batch_decay_single_step_pick_and_stabilize_conservation() {
    let mut empty = Batch::default();
    empty.decay();
    assert!(empty.is_empty() && empty.stabilize() == 0);

    // One millipart of Fresh steps only to Passing, never skipping a stage.
    let mut tiny = Batch::fresh(1);
    tiny.decay();
    assert_eq!(
        (tiny.live, tiny.shards, tiny.long, tiny.total()),
        ([0, 1, 0], 0, 0, 1)
    );

    let mut mixed = Batch {
        live: [100 * UNIT, 80 * UNIT, 40 * UNIT],
        long: 10 * UNIT,
        shards: 5 * UNIT,
    };
    let before = mixed.total();
    let picked = mixed.pick(Nuclide::Passing);
    assert_eq!((picked.live, mixed.live[1]), ([0, 80 * UNIT, 0], 0));
    assert_eq!(picked.total() + mixed.total(), before);

    let mut raw = Batch {
        live: [40 * UNIT, 40 * UNIT, 40 * UNIT],
        long: 3 * UNIT,
        shards: 7 * UNIT,
    };
    let raw_total = raw.total();
    let kept = raw.stabilize();
    assert_eq!(kept, (40 * 4 + 40 * 3 + 40 * 2) * UNIT / 4);
    assert_eq!((raw.hot(), kept + raw.total()), (0, raw_total));
}

#[test]
fn route_zero_clamps_to_one_second_and_splitter_prefers_fixer() {
    let mut line = make_line(Run::Short, Nuclide::Fresh);
    line.cells.get_mut(&SPLIT_SITE).unwrap().ready = Batch::fresh(50 * UNIT);
    // Latch is closer (0s) than Fixer (5s), yet Splitter must prefer Fixer.
    let routes = |from, to| match (from, to) {
        (SPLIT_SITE, LATCH_SITE) => Some(0),
        (SPLIT_SITE, FIX_SITE) => Some(5),
        _ => None,
    };
    line.second(1, |_| full_supply(Thickness::Thin, 0), routes, |_, _| {});
    assert_eq!(line.flights.len(), 1);
    assert_eq!((line.flights[0].to, line.flights[0].left), (FIX_SITE, 5));

    // With Fixer occupied (inbound), Splitter falls back to Latch and clamps 0s -> 1s.
    line.cells.get_mut(&SPLIT_SITE).unwrap().ready = Batch::fresh(50 * UNIT);
    line.second(2, |_| full_supply(Thickness::Thin, 0), routes, |_, _| {});
    let latch_flight = line.flights.iter().find(|f| f.to == LATCH_SITE).unwrap();
    assert_eq!(latch_flight.left, 1);
}

#[test]
fn latch_cadence_release_threshold_and_capacity_gate() {
    let mut line = Line::default();
    let mut latch = Cell::new(Kind::Latch);
    latch.batch = Batch::fresh(LATCH_RELEASE - 1);
    line.cells.insert(LATCH_SITE, latch);
    line.cells.insert(FIX_SITE, Cell::new(Kind::Fixer));
    assert!(line.cells[&LATCH_SITE].working());

    let s = Supply {
        powered: true,
        ..Supply::default()
    };
    line.second(1, |_| s, |_, _| Some(1), |_, _| {});
    assert_eq!(line.cells[&LATCH_SITE].batch.live[0], LATCH_RELEASE - 1);
    assert!(line.flights.is_empty());

    line.second(LATCH_SLOW, |_| s, |_, _| Some(1), |_, _| {});
    assert!(line.cells[&LATCH_SITE].batch.live[0] < LATCH_RELEASE - 1);

    line.cells.get_mut(&LATCH_SITE).unwrap().batch = Batch::fresh(LATCH_RELEASE);
    line.second(LATCH_SLOW + 1, |_| s, |_, _| Some(2), |_, _| {});
    assert_eq!(line.cells[&LATCH_SITE].made, 1);
    assert_eq!((line.flights.len(), line.flights[0].to), (1, FIX_SITE));

    let mut capped = Line::default();
    let mut full_latch = Cell::new(Kind::Latch);
    full_latch.batch = Batch::fresh(LATCH_CAP);
    capped.cells.insert(LATCH_SITE, full_latch);
    let mut splitter = Cell::new(Kind::Splitter);
    splitter.ready = Batch::fresh(10 * UNIT);
    capped.cells.insert(SPLIT_SITE, splitter);
    capped.second(1, |_| s, |_, _| Some(1), |_, _| {});
    assert!(capped.flights.is_empty());
}

#[test]
fn remove_cancels_inflight_batches_and_preserves_other_cells() {
    let mut line = make_line(Run::Short, Nuclide::Fresh);
    line.cells.get_mut(&SPLIT_SITE).unwrap().ready = Batch::fresh(50 * UNIT);
    let route = |from, to| (from == SPLIT_SITE && to == FIX_SITE).then_some(3);
    line.second(1, |_| full_supply(Thickness::Thin, 0), route, |_, _| {});
    assert!(line.flights.len() == 1 && line.cells[&FIX_SITE].inbound);

    assert!(line.remove(FIX_SITE).is_some());
    assert!(line.flights.is_empty() && line.cells.contains_key(&SPLIT_SITE));
    assert!(line.remove(FIX_SITE).is_none());
}

#[test]
fn target_medium_coolers_and_item_emission_boundary() {
    let measure = |coolers| {
        let mut l = Line::default();
        l.cells.insert(TARGET_SITE, Cell::new(Kind::Target));
        let (mut used, mut spent) = (0_u32, 0_u32);
        let s = full_supply(Thickness::Medium, coolers);
        for sec in 1..=(u64::from(Run::Short.secs()) + 1) {
            l.second(
                sec,
                |_| s,
                |_, _| None,
                |_, g| match g {
                    Goods::UseTarget(_) => used += 1,
                    Goods::SpentTarget(_) => spent += 1,
                    _ => {}
                },
            );
        }
        let cell = &l.cells[&TARGET_SITE];
        (used, spent, cell.ready.total() + cell.tray.total())
    };
    let (u3, sp3, t3) = measure(Thickness::Medium.coolers() - 1);
    let (u4, sp4, t4) = measure(Thickness::Medium.coolers());
    assert_eq!((u3, sp3, u4, sp4), (1, 1, 1, 1));
    assert_eq!(t3 * 2, t4);

    let mut fix_line = Line::default();
    let mut fixer = Cell::new(Kind::Fixer);
    fixer.batch = Batch::fresh(ITEM_MILLIS - 1);
    fix_line.cells.insert(FIX_SITE, fixer);
    let mut out_items = 0_u32;
    let total_secs = u64::from(SPLIT_SECS + FIX_SECS);
    for sec in 1..=total_secs {
        fix_line.second(
            sec,
            |_| full_supply(Thickness::Thin, 0),
            |_, _| None,
            |_, g| {
                if let Goods::Island(n) = g {
                    out_items += n;
                }
            },
        );
    }
    assert_eq!((out_items, fix_line.cells[&FIX_SITE].made), (0, 1));

    fix_line.cells.get_mut(&FIX_SITE).unwrap().island = ITEM_MILLIS;
    fix_line.second(
        total_secs + 1,
        |_| full_supply(Thickness::Thin, 0),
        |_, _| None,
        |_, g| {
            if let Goods::Island(n) = g {
                out_items += n;
            }
        },
    );
    assert_eq!((out_items, fix_line.cells[&FIX_SITE].island), (1, 0));
}
