//! A line owns 256 items and 21 physical pipes, including spare hardware.
use mw_factory::freight::{
    Cell, Freight,
    Kind::{Open, Sealed},
};

const LINE: [Cell; 5] = [[-2, 0, 0], [-1, 0, 0], [0, 0, 0], [1, 0, 0], [2, 0, 0]];

fn conserved(f: &Freight) {
    let moving = f.pipes().map(|(_, _, n, _)| n).sum::<u32>();
    let dropped = f.drops().map(|(_, _, n)| n).sum::<u32>();
    assert_eq!(
        f.source() + moving + dropped + f.packed() + f.loose() + f.sink(),
        256
    );
    for (kind, total) in [(Open, 13), (Sealed, 8)] {
        let installed = f.pipes().filter(|p| p.1 == kind).count() as u32;
        let ground = f.drops().filter(|p| p.1 == kind).count() as u32;
        assert_eq!(installed + ground + f.spares(kind), total);
    }
}

fn reload(f: Freight) -> Freight {
    conserved(&f);
    let restored = Freight::restore(&f.save()).unwrap();
    assert_eq!(restored, f);
    restored
}

fn upgrade(f: &mut Freight, cell: Cell) {
    f.remove(cell).unwrap();
    assert!(f.pickup(cell));
    f.place(cell, Sealed).unwrap();
}

#[test]
fn first_packet_pays_for_every_pipe_then_the_slowest_sets_the_rate() {
    assert_eq!((Open.rate(), Sealed.rate()), (4, 8));
    for (sealed, first_ms, interval_ms) in [
        ([false; 5], 5_000, 1_000),
        ([true, true, false, true, true], 3_000, 1_000),
        ([true; 5], 2_500, 500),
    ] {
        let mut f = Freight::new();
        for (pos, fast) in LINE.into_iter().zip(sealed) {
            if fast {
                upgrade(&mut f, pos);
            }
        }
        assert_eq!(f.source(), 256);
        f.advance(0, &LINE);
        assert_eq!(f.source(), 252);
        for n in 0..16 {
            let delta = if n == 0 { first_ms } else { interval_ms };
            f.advance(delta - 1, &LINE);
            assert_eq!(f.sink(), 4 * n);
            f.advance(1, &LINE);
            assert_eq!(f.now_ms(), u64::from(first_ms + n * interval_ms));
            assert_eq!(f.sink(), 4 * (n + 1));
            conserved(&f);
        }
    }
}

#[test]
fn long_full_sink_wait_never_banks_unused_transfer_credit() {
    let mut f = Freight::new();
    f.advance(u32::MAX, &LINE);
    assert_eq!((f.sink(), f.source()), (64, 172));
    assert!(f.pipes().all(|p| (p.2, p.3) == (4, 1_000)));
    f = reload(f);
    assert_eq!(f.unload(), 64);
    assert_eq!(f.unload(), 0);
    // One completed packet was queued at the sink. Its successor must
    // spend another second in the final pipe before it can be delivered.
    f.advance(0, &LINE);
    assert_eq!((f.sink(), f.source(), f.loose()), (4, 168, 64));
    f.advance(999, &LINE);
    assert_eq!(f.sink(), 4);
    f.advance(1, &LINE);
    assert_eq!(f.sink(), 8);
    assert_eq!(f.now_ms(), u64::from(u32::MAX) + 1_000);
    conserved(&f);
}

#[test]
fn breaking_at_the_crossing_drops_only_the_packet_already_inside() {
    let mut before = Freight::new();
    before.advance(3_999, &LINE);
    let mut after = before.clone();
    after.advance(1, &LINE);
    let tail = LINE[4];
    before.remove(tail).unwrap();
    assert_eq!(before.drops().collect::<Vec<_>>(), [(tail, Open, 0)]);
    conserved(&before);
    after.remove(tail).unwrap();
    assert_eq!(after.drops().collect::<Vec<_>>(), [(tail, Open, 4)]);
    assert_eq!((after.sink(), after.loose()), (0, 0));
    let mut f = reload(after);
    let original = f.clone();
    assert!(f.remove(tail).is_err());
    assert!(f.place(tail, Sealed).is_err());
    assert_eq!(f, original);
    assert!(f.pickup(tail));
    assert!(!f.pickup(tail));
    assert_eq!((f.loose(), f.packed(), f.spares(Open)), (4, 0, 9));
    f.place(tail, Open).unwrap();
    assert_eq!(f.pipes().find(|p| p.0 == tail).unwrap().2, 0);
    let source = f.source();
    assert_eq!(f.feed(), 4);
    assert_eq!(f.feed(), 0);
    assert_eq!(f.source(), source + 4);
    conserved(&f);
}

#[test]
fn packed_pipe_is_selected_before_empty_spares_and_resumes_once() {
    let mut f = Freight::new();
    // Leave a lower-index empty casing in the inventory before packing.
    let spare = [0, 0, 3];
    f.place(spare, Sealed).unwrap();
    let tail = LINE[4];
    upgrade(&mut f, tail);
    f.remove(spare).unwrap();
    assert!(f.pickup(spare));
    f.advance(4_123, &LINE);
    f.remove(tail).unwrap();
    f.advance(10_000, &[]);
    assert_eq!(f.drops().collect::<Vec<_>>(), [(tail, Sealed, 4)]);
    f = reload(f);
    assert!(f.pickup(tail));
    assert_eq!((f.packed(), f.loose(), f.spares(Sealed)), (4, 0, 8));
    assert_eq!(f.feed(), 0);
    f = reload(f);
    f.place(tail, Sealed).unwrap();
    assert_eq!(f.packed(), 0);
    assert_eq!(
        f.pipes().find(|p| p.0 == tail),
        Some((tail, Sealed, 4, 123))
    );
    f.advance(376, &LINE);
    assert_eq!(f.sink(), 0);
    f.advance(1, &LINE);
    assert_eq!(f.sink(), 4);
    f.advance(0, &LINE);
    assert_eq!(f.sink(), 4);
    conserved(&f);
}

#[test]
fn bypass_does_not_transfer_or_reset_cargo_on_the_abandoned_leg() {
    let mut f = Freight::new();
    f.advance(2_250, &LINE);
    let center = |s: &Freight| s.pipes().find(|p| p.0 == LINE[2]).unwrap();
    assert_eq!(center(&f), (LINE[2], Open, 4, 250));
    let frozen = f.pipes().collect::<Vec<_>>();
    f.advance(123_456, &[]);
    assert_eq!(f.pipes().collect::<Vec<_>>(), frozen);
    let bypass = [
        LINE[0],
        LINE[1],
        [-1, 0, 1],
        [0, 0, 1],
        [1, 0, 1],
        LINE[3],
        LINE[4],
    ];
    for &cell in &bypass[2..5] {
        f.place(cell, Open).unwrap();
    }
    // The packet in the second pipe has 750 ms left plus five full hops.
    f.advance(5_749, &bypass);
    assert_eq!(f.sink(), 0);
    f.advance(1, &bypass);
    assert_eq!(f.sink(), 4);
    f = reload(f);
    assert_eq!(center(&f), (LINE[2], Open, 4, 250));
    f.advance(749, &LINE);
    assert_eq!(center(&f).3, 999);
    f.advance(1, &LINE);
    assert_eq!(center(&f).3, 1_000); // Next pipe still occupied.
    f.advance(250, &LINE);
    assert_eq!(center(&f).3, 0);
    conserved(&f);
}

#[test]
fn invalid_routes_only_advance_the_clock() {
    let mut f = Freight::new();
    f.advance(850, &LINE);
    let min = [i32::MIN; 3];
    let max = [i32::MAX; 3];
    f.place(min, Open).unwrap();
    f.place(max, Open).unwrap();
    let mut disconnected = f.clone();
    for route in [
        &[LINE[0], LINE[2]][..],
        &[LINE[0], LINE[1], LINE[0]],
        &[LINE[0], [-2, 1, 0]],
        &[LINE[0]; 22],
        &[min, max],
    ] {
        disconnected.advance(10_000, &[]);
        f.advance(10_000, route);
        assert_eq!(f, disconnected);
    }
    conserved(&f);
}

#[test]
fn arbitrary_time_partitions_and_reload_match_direct_jumps() {
    let mut direct = Freight::default();
    for i in [0, 2, 3, 4] {
        upgrade(&mut direct, LINE[i]);
    }
    let mut segmented = direct.clone();
    let mut seed = 618_u32;
    for duration in [0, 417, 2_583, 1, 7_777, 30_000, 15_030, 100_000, 12_501] {
        direct.advance(duration, &LINE);
        let mut remaining = duration;
        segmented.advance(0, &LINE);
        while remaining > 0 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let step = remaining.min(1 + seed % 1_577);
            segmented.advance(step, &LINE);
            remaining -= step;
            conserved(&segmented);
        }
        segmented = reload(segmented);
        assert_eq!(direct, segmented);
        if direct.sink() == 64 {
            assert_eq!(direct.unload(), segmented.unload());
        }
    }
    conserved(&direct);
}

#[test]
fn equal_detours_use_coordinate_order_even_when_placed_backwards() {
    let mut f = Freight::new();
    let (source, sink) = ([-3, 0, 0], [3, 0, 0]);
    for y in [1, -1] {
        for x in (-1..=1).rev() {
            f.place([x, y, 0], Sealed).unwrap();
        }
    }
    let mut straight = vec![source];
    straight.extend(LINE);
    straight.push(sink);
    assert_eq!(f.route(source, sink), straight);
    f.remove([0, 0, 0]).unwrap();
    let expected = vec![
        source,
        LINE[0],
        LINE[1],
        [-1, -1, 0],
        [0, -1, 0],
        [1, -1, 0],
        LINE[3],
        LINE[4],
        sink,
    ];
    assert_eq!(reload(f.clone()).route(source, sink), expected);
    f.remove([0, -1, 0]).unwrap();
    assert_eq!(f.route(source, sink)[4], [0, 1, 0]);
    f.remove([0, 1, 0]).unwrap();
    assert!(f.route(source, sink).is_empty());
}

#[test]
fn finite_source_drains_the_last_packet_once_and_restarts_only_after_feeding() {
    let mut f = Freight::new();
    // 64 packets finish at 5, 6, ..., 68 seconds without congestion.
    for delay in [20_000, 16_000, 16_000] {
        f.advance(delay, &LINE);
        assert_eq!(f.unload(), 64);
    }
    f.advance(15_999, &LINE);
    assert_eq!((f.source(), f.sink(), f.loose()), (0, 60, 192));
    f = reload(f);
    f.advance(1, &LINE);
    assert_eq!(f.unload(), 64);
    f.advance(u32::MAX, &LINE);
    assert_eq!((f.source(), f.sink(), f.loose()), (0, 0, 256));
    assert_eq!(f.feed(), 256);
    assert_eq!(f.feed(), 0);
    f.advance(4_999, &LINE);
    assert_eq!(f.sink(), 0);
    f.advance(1, &LINE);
    assert_eq!(f.sink(), 4);
    conserved(&f);
}
