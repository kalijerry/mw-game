//! Cross-module wiring tests for `mw-zone` (scheduler, tick, load, and save).

use mw_zone::{
    Boundary, Capacity, Done, Limit, Priority, Request, RestoreError, Scheduler, ZoneId, TICK_MS,
    WINDOW_TICKS,
};

fn cap(units: u32, per_request: u32, slots: u32) -> Capacity {
    Capacity {
        units,
        per_request,
        slots,
    }
}

fn req(key: u64, cost: u32, class: Priority, slot: bool) -> Request {
    Request {
        key,
        cost,
        class,
        slot,
    }
}

fn link(a: u32, b: u32, units: u32, open: bool) -> Boundary {
    Boundary {
        a: ZoneId(a),
        b: ZoneId(b),
        units,
        open,
    }
}

fn advance_keys(s: &mut Scheduler, now_ms: u64) -> Vec<(u64, u32, u64)> {
    let mut done = Vec::new();
    s.advance(now_ms, &mut done);
    done.into_iter()
        .map(|d| (d.key, d.zone.0, d.at_ms))
        .collect()
}

fn patch_u64(buf: &mut [u8], offset: usize, value: u64) {
    buf[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn patch_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn retarget_transfers_held_and_active_slots_across_zones() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(8, 4, 1));
    s.set_zone(ZoneId(2), cap(8, 4, 1));

    // Request 1 finishes in zone 1 and holds its slot; request 2 stays blocked.
    assert!(s.submit(ZoneId(1), req(1, 2, Priority::Normal, true)));
    assert!(s.submit(ZoneId(1), req(2, 2, Priority::Normal, true)));
    assert_eq!(advance_keys(&mut s, TICK_MS), vec![(1, 1, TICK_MS)]);
    assert_eq!(s.load(ZoneId(1)).unwrap().limit, Limit::Slots);

    // Move held request 1 to zone 2; zone 1 frees its slot, zone 2 becomes full.
    assert!(s.retarget(1, ZoneId(2)));
    assert!(s.submit(ZoneId(2), req(3, 2, Priority::Normal, true)));
    assert_eq!(advance_keys(&mut s, 2 * TICK_MS), vec![(2, 1, 2 * TICK_MS)]);
    assert_eq!(s.load(ZoneId(2)).unwrap().limit, Limit::Slots);

    // Releasing request 1 now frees zone 2's slot, allowing request 3 to finish.
    assert!(s.release(1));
    assert_eq!(advance_keys(&mut s, 3 * TICK_MS), vec![(3, 2, 3 * TICK_MS)]);

    // Retarget an in-flight slot-holding request: progress and slot follow it.
    assert!(s.release(2));
    assert!(s.release(3));
    assert!(s.submit(ZoneId(1), req(4, 6, Priority::Normal, true)));
    assert_eq!(advance_keys(&mut s, 4 * TICK_MS), vec![]);
    assert!(s.retarget(4, ZoneId(2)));
    // Zone 2 already had slot 0 free; now request 4 finishes its remaining 2 units there.
    assert_eq!(advance_keys(&mut s, 5 * TICK_MS), vec![(4, 2, 5 * TICK_MS)]);
    assert!(!s.retarget(4, ZoneId(99)));
    assert!(!s.retarget(999, ZoneId(1)));
}

#[test]
fn zero_cost_and_zero_per_request_normalize_and_survive_reload() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4, 0, 1));
    assert!(s.submit(ZoneId(1), req(10, 0, Priority::Normal, true)));
    assert!(s.submit(ZoneId(1), req(11, 2, Priority::Normal, false)));
    assert!(s.submit(ZoneId(1), req(12, 0, Priority::Normal, true)));

    let bytes = s.save();
    let mut restored = Scheduler::restore(&bytes).expect("valid snapshot");
    assert_eq!(restored.save(), bytes);
    assert_eq!(restored.next_event_ms(), s.next_event_ms());

    // per_request=0 acts as 1; cost=0 acts as 1.
    // Tick 1: req 10 (cost 1) completes and holds slot; req 11 gets 1 of 2; req 12 blocked.
    assert_eq!(advance_keys(&mut s, TICK_MS), vec![(10, 1, TICK_MS)]);
    assert_eq!(advance_keys(&mut restored, TICK_MS), vec![(10, 1, TICK_MS)]);
    assert_eq!(s.save(), restored.save());

    // Save again with one held, one in-flight ready, and one blocked.
    let mid = s.save();
    let mut mid_restored = Scheduler::restore(&mid).expect("valid mid snapshot");
    assert_eq!(
        advance_keys(&mut s, 2 * TICK_MS),
        vec![(11, 1, 2 * TICK_MS)]
    );
    assert_eq!(
        advance_keys(&mut mid_restored, 2 * TICK_MS),
        vec![(11, 1, 2 * TICK_MS)]
    );
    assert_eq!(mid_restored.load(ZoneId(1)).unwrap().limit, Limit::Slots);
    assert!(mid_restored.release(10));
    assert_eq!(
        advance_keys(&mut mid_restored, 3 * TICK_MS),
        vec![(12, 1, 3 * TICK_MS)]
    );
}

#[test]
fn parallel_boundaries_sum_and_ignored_links_never_wake() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(0, 8, 2));
    s.set_zone(ZoneId(2), cap(10, 8, 2));

    // Self-loop, closed, and zero-unit boundaries must not provide borrowing or wake.
    s.set_boundaries(vec![
        link(1, 1, 10, true),
        link(1, 2, 10, false),
        link(1, 2, 0, true),
    ]);
    assert!(s.submit(ZoneId(1), req(1, 5, Priority::Normal, false)));
    assert_eq!(s.next_event_ms(), None);
    assert_eq!(s.load(ZoneId(1)).unwrap().limit, Limit::Capacity);

    // Two parallel open boundaries between 1 and 2 sum their caps (2 + 3 = 5).
    s.set_boundaries(vec![link(1, 2, 2, true), link(2, 1, 3, true)]);
    assert_eq!(s.next_event_ms(), Some(TICK_MS));
    assert_eq!(advance_keys(&mut s, TICK_MS), vec![(1, 1, TICK_MS)]);
    assert_eq!(s.load(ZoneId(1)).unwrap().borrowed, 5);
    assert_eq!(s.load(ZoneId(2)).unwrap().lent, 5);

    // Removing a lender with a stale boundary referencing it must stay clean.
    assert!(s.submit(ZoneId(1), req(2, 4, Priority::Normal, false)));
    assert!(s.remove_zone(ZoneId(2)).is_empty());
    assert_eq!(s.next_event_ms(), None);
    assert_eq!(advance_keys(&mut s, 2 * TICK_MS), vec![]);
    assert_eq!(s.load(ZoneId(1)).unwrap().oldest_wait_ms, TICK_MS);
}

#[test]
fn load_window_expires_and_clamps_on_capacity_shrink() {
    let mut s = Scheduler::new();
    assert_eq!(s.load(ZoneId(42)), None);
    s.set_zone(ZoneId(1), cap(10, 10, 2));
    s.set_zone(ZoneId(2), cap(0, 10, 2));
    s.set_boundaries(vec![link(1, 2, 6, true)]);
    assert!(s.submit(ZoneId(2), req(1, 6, Priority::Normal, false)));
    assert_eq!(advance_keys(&mut s, TICK_MS), vec![(1, 2, TICK_MS)]);

    let busy_load = s.load(ZoneId(1)).unwrap();
    assert_eq!((busy_load.used, busy_load.lent), (6, 6));
    assert_eq!(busy_load.available, 10 * WINDOW_TICKS);

    // Shrinking capacity below prior window usage clamps used to available.
    s.set_zone(ZoneId(1), cap(0, 10, 2));
    let shrunk = s.load(ZoneId(1)).unwrap();
    assert_eq!((shrunk.used, shrunk.available), (0, 0));

    // After WINDOW_TICKS idle ticks, borrowed/lent history rolls out of the window.
    s.set_zone(ZoneId(1), cap(10, 10, 2));
    let mut done: Vec<Done> = Vec::new();
    s.advance((1 + WINDOW_TICKS) * TICK_MS, &mut done);
    assert!(done.is_empty());
    let expired = s.load(ZoneId(1)).unwrap();
    assert_eq!((expired.used, expired.lent), (0, 0));
    assert_eq!(s.load(ZoneId(2)).unwrap().borrowed, 0);

    // Backward advance is strictly a no-op.
    assert!(s.submit(ZoneId(1), req(2, 1, Priority::Normal, false)));
    s.advance(TICK_MS, &mut done);
    assert!(done.is_empty());
    assert_eq!(s.next_event_ms(), Some((2 + WINDOW_TICKS) * TICK_MS));
}

#[test]
fn borrower_fairness_persists_across_save_and_restore() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(0, 4, 2));
    s.set_zone(ZoneId(2), cap(0, 4, 2));
    s.set_zone(ZoneId(3), cap(4, 4, 2));
    s.set_boundaries(vec![link(1, 3, 4, true), link(2, 3, 4, true)]);
    assert!(s.submit(ZoneId(1), req(1, 8, Priority::Normal, false)));
    assert!(s.submit(ZoneId(2), req(2, 8, Priority::Normal, false)));

    let mut plain = s.clone();
    // Tick 1: zone 1 borrows (tie broken by ZoneId), updating borrowed_at = 1.
    assert_eq!(advance_keys(&mut plain, TICK_MS), vec![]);
    let mut reloaded = Scheduler::restore(&plain.save()).expect("valid fairness save");

    // Tick 2: zone 2 has older borrowed_at (0 < 1), so zone 2 borrows next.
    assert_eq!(advance_keys(&mut plain, 2 * TICK_MS), vec![]);
    assert_eq!(advance_keys(&mut reloaded, 2 * TICK_MS), vec![]);
    assert_eq!(plain.save(), reloaded.save());

    // Tick 3: zone 1 borrows again and finishes; tick 4: zone 2 finishes.
    let expected = vec![(1, 1, 3 * TICK_MS), (2, 2, 4 * TICK_MS)];
    assert_eq!(advance_keys(&mut plain, 4 * TICK_MS), expected);
    assert_eq!(advance_keys(&mut reloaded, 4 * TICK_MS), expected);
    assert_eq!(plain.save(), reloaded.save());
}

#[test]
fn save_bytes_are_order_independent_and_reject_corrupt_fields() {
    let mut a = Scheduler::new();
    a.set_zone(ZoneId(1), cap(4, 4, 1));
    a.set_zone(ZoneId(2), cap(4, 4, 1));
    let mut b = Scheduler::new();
    b.set_zone(ZoneId(2), cap(4, 4, 1));
    b.set_zone(ZoneId(1), cap(4, 4, 1));
    assert_eq!(a.save(), b.save());

    assert_eq!(Scheduler::restore(&[]).err(), Some(RestoreError::Truncated));

    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4, 4, 1));
    assert!(s.submit(ZoneId(1), req(7, 4, Priority::Normal, true)));
    assert_eq!(advance_keys(&mut s, TICK_MS), vec![(7, 1, TICK_MS)]);
    let good = s.save();

    // Header: version(1) + tick(8) + seq(8) + zone_count(4) = 21 bytes.
    // Zone record: id(4) + cap(12) + borrowed_at(8) = 24 bytes (borrowed_at at 37..45).
    // Boundary count(4) at 45..49, place count(4) at 49..53.
    // Held place record: key(8) + tag(1) + zone(4) = 13 bytes (key 53..61, tag 61, zone 62..66).
    let mut bad_ver = good.clone();
    bad_ver[0] = 2;
    assert_eq!(
        Scheduler::restore(&bad_ver).err(),
        Some(RestoreError::Version(2))
    );

    let mut bad_borrowed_at = good.clone();
    patch_u64(&mut bad_borrowed_at, 37, 99);
    assert_eq!(
        Scheduler::restore(&bad_borrowed_at).err(),
        Some(RestoreError::Corrupt)
    );

    let mut bad_zone = good.clone();
    patch_u32(&mut bad_zone, 62, 999);
    assert_eq!(
        Scheduler::restore(&bad_zone).err(),
        Some(RestoreError::Corrupt)
    );

    // Build a snapshot with one queued request and corrupt its class, left, since, and seq.
    let mut q = Scheduler::new();
    q.set_zone(ZoneId(1), cap(4, 4, 1));
    assert!(q.submit(ZoneId(1), req(1, 5, Priority::Normal, false)));
    let q_good = q.save();
    let rec = q_good.len() - 35; // key(8) tag(1) zone(4) class(1) seq(8) left(4) flags(1) since(8)
    for (offset, mutate) in [
        (rec + 13, 3u64), // class >= CLASSES
        (rec + 22, 0u64), // left == 0
        (rec + 27, 5u64), // since > tick
        (rec + 14, 1u64), // seq >= s.seq
    ] {
        let mut bad = q_good.clone();
        match offset - rec {
            13 => bad[offset] = mutate as u8,
            22 => patch_u32(&mut bad, offset, mutate as u32),
            _ => patch_u64(&mut bad, offset, mutate),
        }
        assert_eq!(
            Scheduler::restore(&bad).err(),
            Some(RestoreError::Corrupt),
            "offset {offset}"
        );
    }
}
