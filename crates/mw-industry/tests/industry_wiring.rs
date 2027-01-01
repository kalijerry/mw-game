//! Cross-module wiring tests for `mw-core` contracts and `mw-industry::Line`.

use mw_core::{Delivery, Order, Recipe, Snapshot};
use mw_industry::Line;

fn assert_snapshot_conservation(snapshot: Snapshot, order: Order) {
    assert_eq!(
        snapshot.in_transit + snapshot.waiting + snapshot.assembling + snapshot.delivered,
        snapshot.pressed,
        "pressed units must partition cleanly across transit, queue, assembly, and delivered"
    );
    assert!(
        snapshot.pressed + snapshot.pressing <= order.units,
        "in-flight and completed units cannot exceed order size"
    );
    assert_eq!(snapshot.pressed % order.batch_units, 0);
    assert_eq!(snapshot.pressing % order.batch_units, 0);
    assert_eq!(snapshot.in_transit % order.batch_units, 0);
    assert_eq!(snapshot.waiting % order.batch_units, 0);
    assert_eq!(snapshot.assembling % order.batch_units, 0);
    assert_eq!(snapshot.delivered % order.batch_units, 0);
}

fn drive_by_internal_events(line: &mut Line, order: Order) -> Vec<Snapshot> {
    let mut trace = vec![line.snapshot()];
    let mut prev_event = 0u64;
    while let Some(next_ms) = line.next_internal_event_ms() {
        assert!(
            next_ms > prev_event,
            "internal event clock must strictly increase"
        );
        prev_event = next_ms;
        line.advance_to(next_ms, None).unwrap();
        assert_eq!(line.now_ms(), next_ms);
        let snap = line.snapshot();
        assert_snapshot_conservation(snap, order);
        trace.push(snap);
    }
    trace
}

#[test]
fn chunk_sizes_and_event_stepping_match_single_jump_deterministically() {
    let order = Order {
        units: 36,
        batch_units: 6,
    };
    let recipes = [
        Recipe {
            press_batch_ms: 5,
            transport_ms: 4,
            assembly_batch_ms: 11,
        },
        Recipe {
            press_batch_ms: 11,
            transport_ms: 4,
            assembly_batch_ms: 5,
        },
        Recipe {
            press_batch_ms: 7,
            transport_ms: 3,
            assembly_batch_ms: 7,
        },
    ];

    for recipe in recipes {
        let mut event_line = Line::new(order, recipe, true).unwrap();
        let trace = drive_by_internal_events(&mut event_line, order);
        let done_ms = event_line
            .completed_at_ms()
            .expect("powered line must finish");
        assert_eq!(trace.last().unwrap().delivered, order.units);
        assert_eq!(trace.last().unwrap().delivery, Delivery::At(done_ms));

        for snap in &trace {
            assert_eq!(
                snap.delivery,
                Delivery::At(done_ms),
                "uninterrupted estimate must predict exact completion for {recipe:?}"
            );
        }

        let mut single_jump = Line::new(order, recipe, true).unwrap();
        single_jump.advance_to(done_ms, None).unwrap();
        assert_eq!(single_jump, event_line);

        for chunk in [1u64, 3, 7, 13, 29] {
            let mut stepped = Line::new(order, recipe, true).unwrap();
            let mut t = 0u64;
            while t < done_ms {
                t = t.saturating_add(chunk).min(done_ms);
                stepped.advance_to(t, None).unwrap();
                assert_snapshot_conservation(stepped.snapshot(), order);
            }
            assert_eq!(stepped, event_line, "chunk={chunk} recipe={recipe:?}");
        }
    }
}

#[test]
fn power_off_after_all_batches_pressed_still_reports_committed_delivery() {
    let order = Order {
        units: 20,
        batch_units: 5,
    };
    let recipe = Recipe {
        press_batch_ms: 4,
        transport_ms: 6,
        assembly_batch_ms: 10,
    };
    let mut line = Line::new(order, recipe, true).unwrap();
    // All 4 batches finish pressing at t=16; power off right after press completes.
    line.advance_to(16, Some(false)).unwrap();
    let snap = line.snapshot();
    assert_eq!(snap.pressed, order.units);
    assert_eq!(snap.pressing, 0);
    assert!(!snap.press_powered);
    assert_eq!(snap.press_progress_ms, 0);
    assert_eq!(snap.delivery, Delivery::At(50));

    line.advance_to(49, None).unwrap();
    assert_eq!(line.completed_at_ms(), None);
    assert_eq!(line.snapshot().delivery, Delivery::At(50));
    assert_snapshot_conservation(line.snapshot(), order);

    line.advance_to(50, None).unwrap();
    assert_eq!(line.completed_at_ms(), Some(50));
    assert_eq!(line.snapshot().delivered, order.units);
    assert_eq!(line.snapshot().delivery, Delivery::At(50));
    assert_eq!(line.next_internal_event_ms(), None);

    // Post-completion observations and power toggles keep delivery frozen.
    line.advance_to(90, Some(true)).unwrap();
    assert_eq!(line.completed_at_ms(), Some(50));
    assert_eq!(line.snapshot().delivery, Delivery::At(50));
    assert_eq!(line.snapshot().pressing, 0);
}

#[test]
fn simultaneous_press_arrival_and_assembly_settle_atomically() {
    let order = Order {
        units: 12,
        batch_units: 4,
    };
    let recipe = Recipe {
        press_batch_ms: 5,
        transport_ms: 5,
        assembly_batch_ms: 5,
    };
    // Timeline:
    // t=5: batch 1 pressed -> arrives t=10
    // t=10: batch 2 pressed (arrives t=15), batch 1 arrives -> assembly starts (ends t=15)
    // t=15: batch 3 pressed (arrives t=20), batch 1 delivered, batch 2 arrives -> assembly starts (ends t=20)
    let mut line = Line::new(order, recipe, true).unwrap();
    line.advance_to(15, Some(false)).unwrap();
    let s15 = line.snapshot();
    assert_snapshot_conservation(s15, order);
    assert_eq!(
        (
            s15.pressed,
            s15.pressing,
            s15.in_transit,
            s15.waiting,
            s15.assembling,
            s15.delivered
        ),
        (12, 0, 4, 0, 4, 4)
    );
    assert_eq!(s15.delivery, Delivery::At(25));

    line.advance_to(20, None).unwrap();
    let s20 = line.snapshot();
    assert_snapshot_conservation(s20, order);
    assert_eq!(
        (s20.in_transit, s20.waiting, s20.assembling, s20.delivered),
        (0, 0, 4, 8)
    );

    line.advance_to(25, None).unwrap();
    let s25 = line.snapshot();
    assert_snapshot_conservation(s25, order);
    assert_eq!(s25.delivered, 12);
    assert_eq!(line.completed_at_ms(), Some(25));
}

#[test]
fn redundant_power_commands_preserve_state_and_clock() {
    let order = Order {
        units: 18,
        batch_units: 3,
    };
    let recipe = Recipe {
        press_batch_ms: 6,
        transport_ms: 4,
        assembly_batch_ms: 8,
    };
    let mut quiet = Line::new(order, recipe, true).unwrap();
    let mut explicit = quiet.clone();

    quiet.advance_to(4, None).unwrap();
    explicit.advance_to(4, Some(true)).unwrap();
    assert_eq!(explicit, quiet);

    quiet.advance_to(9, Some(false)).unwrap();
    explicit.advance_to(9, Some(false)).unwrap();
    assert_eq!(explicit, quiet);

    quiet.advance_to(15, None).unwrap();
    explicit.advance_to(15, Some(false)).unwrap();
    assert_eq!(explicit, quiet);
    assert_eq!(explicit.snapshot().press_progress_ms, 3);
}

#[test]
fn overflow_bounds_and_invalid_commands_leave_line_unmutated() {
    let order = Order {
        units: 6,
        batch_units: 2,
    };
    // Overflow in (press + transport), (+ assembly), and (* batches).
    assert!(Line::new(
        order,
        Recipe {
            press_batch_ms: u64::MAX,
            transport_ms: 1,
            assembly_batch_ms: 1,
        },
        true
    )
    .is_err());
    assert!(Line::new(
        order,
        Recipe {
            press_batch_ms: u64::MAX - 1,
            transport_ms: 1,
            assembly_batch_ms: 1,
        },
        true
    )
    .is_err());
    assert!(Line::new(
        order,
        Recipe {
            press_batch_ms: u64::MAX / 3,
            transport_ms: 1,
            assembly_batch_ms: 1,
        },
        true
    )
    .is_err());

    let recipe = Recipe {
        press_batch_ms: 3,
        transport_ms: 4,
        assembly_batch_ms: 5,
    };
    let mut line = Line::new(order, recipe, false).unwrap();
    let expected_limit = u64::MAX - (3 + 4 + 5) * 3;
    assert_eq!(line.command_time_limit_ms(), expected_limit);

    let initial = line.clone();
    assert!(line.advance_to(0, Some(true)).is_err());
    assert!(line.advance_to(expected_limit + 1, Some(true)).is_err());
    assert_eq!(line, initial);

    // Pure observations may exceed command_time_limit_ms() all the way to u64::MAX.
    line.advance_to(u64::MAX, None).unwrap();
    assert_eq!(line.now_ms(), u64::MAX);
    assert_eq!(line.snapshot().delivery, Delivery::PressPowerOff);
    assert!(line.advance_to(u64::MAX - 1, None).is_err());
    assert!(line.advance_to(u64::MAX - 1, Some(true)).is_err());
    assert_eq!(line.now_ms(), u64::MAX);
}
