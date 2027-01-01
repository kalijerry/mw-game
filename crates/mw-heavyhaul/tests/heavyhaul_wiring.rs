//! Cross-module wiring tests for depot, grid, haul, crane, prefab, job, and save.

use std::collections::BTreeMap;

use mw_heavyhaul::{
    Cell, Delivery, Depot, LiftRefusal, Limit, LoadError, Mode, Pos, Stall, YardIo, CARRIERS,
    CRADLE, JOBS, MAX_PARTS,
};

#[derive(Default)]
struct Store {
    held: BTreeMap<(Pos, String), u32>,
    out: BTreeMap<(Pos, String), u32>,
    accept: bool,
    takes: u32,
}

impl Store {
    fn new(accept: bool) -> Self {
        Self {
            accept,
            ..Self::default()
        }
    }
    fn give(&mut self, yard: Pos, key: &str, n: u32) {
        *self.held.entry((yard, key.to_owned())).or_default() += n;
    }
    fn stock_of(&self, yard: Pos, key: &str) -> u32 {
        self.held.get(&(yard, key.to_owned())).copied().unwrap_or(0)
    }
    fn delivered(&self, pad: Pos, key: &str) -> u32 {
        self.out.get(&(pad, key.to_owned())).copied().unwrap_or(0)
    }
}

impl YardIo for Store {
    fn stock(&mut self, yard: Pos, key: &str) -> u32 {
        self.stock_of(yard, key)
    }
    fn take(&mut self, yard: Pos, key: &str, n: u32) {
        self.takes += 1;
        let slot = self.held.get_mut(&(yard, key.to_owned())).unwrap();
        assert!(*slot >= n, "take underflow for {key}");
        *slot -= n;
    }
    fn deliver(&mut self, pad: Pos, items: &[(&str, u32)]) -> bool {
        if !self.accept {
            return false;
        }
        for &(key, n) in items {
            *self.out.entry((pad, key.to_owned())).or_default() += n;
        }
        true
    }
}

fn fill(depot: &mut Depot, xs: [i64; 2], y: i64, z0: i64, width: i64, mode: Mode) {
    let cell = Cell {
        mode,
        clearance: None,
        bridge: None,
    };
    for x in xs[0]..=xs[1] {
        for dz in 0..width {
            depot.grid_mut().set([x, y, z0 + dz], Some(cell));
        }
    }
}

fn stock(store: &mut Store, yard: Pos, job: usize, carriers: &[&str], cradles: u32) {
    for &(key, n) in JOBS[job].inputs {
        store.give(yard, key, n);
    }
    for &c in carriers {
        store.give(yard, c, 1);
    }
    if cradles > 0 {
        store.give(yard, CRADLE, cradles);
    }
}

fn base_depot(yard: Pos, pad: Pos, len: i64, width: i64, crane: Option<Pos>) -> Depot {
    let mut depot = Depot::default();
    depot.add_yard(yard);
    depot.add_pad(pad);
    if let Some(c) = crane {
        depot.add_crane(c, 1);
    }
    fill(
        &mut depot,
        [yard[0] + 1, yard[0] + len],
        yard[1],
        yard[2],
        width,
        Mode::Road,
    );
    depot
}

#[test]
fn heavy_job_falls_back_to_barge_with_tandem_cranes() {
    let (yard, pad): (Pos, Pos) = ([0, 10, 0], [21, 10, 0]);
    let mut depot = base_depot(yard, pad, 20, 3, None); // Road width 3 < needed 5.
    assert!(depot.set_job(yard, 2));
    let mut store = Store::new(true);
    let carriers = [CARRIERS[0].0, CARRIERS[1].0, CARRIERS[2].0];
    stock(&mut store, yard, 2, &carriers, 0);

    depot.advance(1_000, &mut store);
    let Some(Stall::Blocked(b, _)) = depot.view(yard).unwrap().stall else {
        panic!("expected road blockage, got {:?}", depot.view(yard));
    };
    assert_eq!(b.limit, Limit::Width);

    // Replace with 5-wide water lane; one large crane lifts 100t < 110t.
    fill(&mut depot, [1, 20], 10, 0, 5, Mode::Water);
    depot.add_crane([21, 10, 10], 1);
    depot.advance(1_000, &mut store);
    let err = LiftRefusal::Overload {
        need: 110,
        have: 100,
    };
    assert_eq!(depot.view(yard).unwrap().stall, Some(Stall::Lift(err)));

    // Second large crane enables tandem lift (80 + 80 = 160t >= 110t).
    depot.add_crane([21, 10, -10], 1);
    depot.advance(1_000, &mut store);
    let run = depot.view(yard).unwrap().run.expect("barge run starts");
    assert!(run.water && run.tandem);
    // 20 cells at 90/min => ceil(20*60/90)=14s one-way, 28s round trip + 30s lift.
    assert_eq!(run.total, 58_000);

    depot.advance(run.total, &mut store);
    assert_eq!(store.delivered(pad, JOBS[2].output.0), JOBS[2].output.1);
    let done = Delivery {
        job: 2,
        split: false,
        water: true,
        tandem: true,
    };
    assert_eq!(depot.take_done(), vec![done]);
}

#[test]
fn output_full_and_removed_pad_hold_cargo_without_loss_or_double_take() {
    let (yard, pad): (Pos, Pos) = ([0, 10, 0], [11, 10, 0]);
    let mut depot = base_depot(yard, pad, 10, 3, Some([11, 10, 6]));
    let mut store = Store::new(false);
    stock(&mut store, yard, 0, &[CARRIERS[0].0], 0);
    depot.advance(1_000, &mut store);
    let run = depot.view(yard).unwrap().run.expect("sets off");
    let takes = store.takes;
    assert!(
        takes > 0
            && JOBS[0]
                .inputs
                .iter()
                .all(|&(k, _)| store.stock_of(yard, k) == 0)
    );

    // Arrival with full output stalls, keeps run, and does not re-take inputs.
    depot.advance(run.total, &mut store);
    let view = depot.view(yard).unwrap();
    assert_eq!(view.stall, Some(Stall::OutputFull));
    assert!(view.run.is_some() && depot.take_done().is_empty());
    assert_eq!(store.takes, takes);

    // Even after output frees up, delivery waits while the pad is removed.
    assert!(depot.remove(pad).is_empty());
    store.accept = true;
    depot.advance(1_000, &mut store);
    assert_eq!(depot.view(yard).unwrap().stall, Some(Stall::OutputFull));
    assert_eq!(store.delivered(pad, JOBS[0].output.0), 0);

    depot.add_pad(pad);
    depot.advance(1_000, &mut store);
    assert!(depot.view(yard).unwrap().run.is_none());
    assert_eq!(store.delivered(pad, JOBS[0].output.0), JOBS[0].output.1);
    assert_eq!((depot.take_done().len(), store.takes), (1, takes));
}

#[test]
fn remove_yard_refunds_in_flight_inputs_and_cradles() {
    let (yard, pad): (Pos, Pos) = ([0, 10, 0], [11, 10, 0]);
    let mut depot = base_depot(yard, pad, 10, 3, Some([11, 10, 6]));
    for x in 9..=11 {
        depot.add_jig([x, 10, 3]);
    }
    assert!(depot.set_parts(yard, 2));
    let mut store = Store::new(true);
    stock(&mut store, yard, 0, &[CARRIERS[0].0], 2);
    depot.advance(1_000, &mut store);
    assert!(depot.view(yard).unwrap().run.is_some());

    let mut expected = JOBS[0].inputs.to_vec();
    expected.push((CRADLE, 2));
    assert_eq!(depot.remove(yard), expected);
    assert!(depot.view(yard).is_none() && depot.remove(yard).is_empty());
}

#[test]
fn invalid_transitions_and_stall_ordering_are_rejected() {
    let (yard_a, yard_b, pad): (Pos, Pos, Pos) = ([0, 10, 0], [22, 10, 0], [11, 10, 0]);
    let mut depot = base_depot(yard_a, pad, 10, 3, None);
    depot.add_yard(yard_b);
    fill(&mut depot, [12, 21], 10, 0, 3, Mode::Road);

    assert!(!depot.set_job([99, 10, 99], 0));
    assert!(!depot.set_job(yard_a, JOBS.len() as u8));
    assert!(!depot.set_parts([99, 10, 99], 1));
    assert!(!depot.set_parts(yard_a, 0));
    assert!(!depot.set_parts(yard_a, (MAX_PARTS + 1) as u8));

    let mut store = Store::new(true);
    depot.advance(1_000, &mut store);
    let miss = Stall::Material(JOBS[0].inputs[0].0);
    assert_eq!(depot.view(yard_a).unwrap().stall, Some(miss));

    assert!(depot.set_parts(yard_a, 2));
    stock(&mut store, yard_a, 0, &[], 1);
    depot.advance(1_000, &mut store);
    assert_eq!(depot.view(yard_a).unwrap().stall, Some(Stall::NoCradle(2)));

    assert!(depot.set_parts(yard_a, 1));
    depot.advance(1_000, &mut store);
    assert_eq!(depot.view(yard_a).unwrap().stall, Some(Stall::NoCarrier));

    store.give(yard_a, CARRIERS[0].0, 1);
    depot.advance(1_000, &mut store);
    let no_crane = Stall::Lift(LiftRefusal::NoCrane);
    assert_eq!(depot.view(yard_a).unwrap().stall, Some(no_crane));

    depot.add_crane([11, 10, 6], 1);
    stock(&mut store, yard_b, 0, &[CARRIERS[0].0], 0);
    depot.advance(1_000, &mut store);
    assert!(depot.view(yard_a).unwrap().run.is_some());
    assert_eq!(depot.view(yard_b).unwrap().stall, Some(Stall::PadBusy));
    assert!(!depot.set_job(yard_a, 1) && !depot.set_parts(yard_a, 2));
}

#[test]
fn large_64bit_coords_roundtrip_and_corrupt_saves_are_rejected() {
    let (bx, bz): (i64, i64) = (1_i64 << 35, -(1_i64 << 34));
    let (yard, pad): (Pos, Pos) = ([bx, 64, bz], [bx + 11, 64, bz]);
    let crane: Pos = [bx + 11, 64, bz + 6];
    let mut depot = base_depot(yard, pad, 10, 3, Some(crane));
    let mut store = Store::new(true);
    stock(&mut store, yard, 0, &[CARRIERS[0].0], 0);
    depot.advance(1_400, &mut store);

    let bytes = depot.save();
    let mut loaded = Depot::load(&bytes).expect("valid save loads");
    assert_eq!(loaded.view(yard), depot.view(yard));
    let pos: Vec<Pos> = loaded.positions().collect();
    assert!(pos.contains(&yard) && pos.contains(&pad) && pos.contains(&crane));

    let run = loaded.view(yard).unwrap().run.unwrap();
    let mut loaded_store = Store::new(true);
    loaded.advance(run.total - run.elapsed + 1_000, &mut loaded_store);
    let out = loaded_store.delivered(pad, JOBS[0].output.0);
    assert_eq!(out, JOBS[0].output.1);

    let (mut bad_ver, mut trailing) = (bytes.clone(), bytes.clone());
    bad_ver[0] = 99;
    trailing.push(0);
    let mut bad_count = vec![1u8];
    bad_count.extend(0u64.to_le_bytes());
    bad_count.extend(999u64.to_le_bytes());
    let truncated = &bytes[..bytes.len() - 1];
    for bad in [&[][..], &bad_ver, truncated, &trailing, &bad_count] {
        assert_eq!(Depot::load(bad).unwrap_err(), LoadError);
    }
}

#[test]
fn advance_chunking_is_deterministic_across_subsecond_steps() {
    let (yard, pad): (Pos, Pos) = ([0, 10, 0], [21, 10, 0]);
    let setup = || {
        let depot = base_depot(yard, pad, 20, 3, Some([21, 10, 6]));
        let mut store = Store::new(true);
        stock(&mut store, yard, 0, &[CARRIERS[0].0], 0);
        (depot, store)
    };
    let (mut coarse, mut s_coarse) = setup();
    let (mut fine, mut s_fine) = setup();
    coarse.advance(51_500, &mut s_coarse);
    for _ in 0..103 {
        fine.advance(500, &mut s_fine);
    }
    assert_eq!(coarse.view(yard), fine.view(yard));
    let key = JOBS[0].output.0;
    assert_eq!(s_coarse.delivered(pad, key), s_fine.delivered(pad, key));
    assert_eq!(coarse.take_done(), fine.take_done());
}
