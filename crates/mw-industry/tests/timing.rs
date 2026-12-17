use mw_core::{Delivery, Order, PowerCommand, Recipe};
use mw_industry::Line;

const ORDER: Order = Order {
    units: 56,
    batch_units: 7,
};
const RECIPE: Recipe = Recipe {
    press_batch_ms: 10,
    transport_ms: 15,
    assembly_batch_ms: 12,
};

fn switch(at_ms: u64, seq: u64, powered: bool) -> PowerCommand {
    PowerCommand {
        at_ms,
        seq,
        powered,
    }
}

#[test]
fn a_pause_at_zero_does_not_create_work_in_progress() {
    let mut line = Line::new(
        ORDER,
        RECIPE,
        vec![switch(0, 1, false), switch(19, 2, true)],
    )
    .unwrap();
    assert_eq!(line.snapshot().pressing, 0);
    assert_eq!(line.snapshot().delivery, Delivery::PressPowerOff);
    line.advance_to(19).unwrap();
    assert_eq!(line.snapshot().pressing, 7);
    assert_eq!(line.snapshot().press_progress_ms, 0);
    assert_eq!(line.snapshot().delivery, Delivery::At(140));
}

#[test]
fn an_indefinite_outage_drains_only_the_dispatched_batches() {
    let mut line = Line::new(ORDER, RECIPE, vec![switch(31, 1, false)]).unwrap();
    line.advance_to(u64::MAX).unwrap();
    let s = line.snapshot();
    assert_eq!(s.pressed, 21);
    assert_eq!(s.delivered, 21);
    assert_eq!(s.pressing, 7);
    assert_eq!(s.press_progress_ms, 1);
    assert_eq!(s.delivery, Delivery::PressPowerOff);
    assert_eq!(line.completed_at_ms(), None);
    assert_eq!(line.next_event_ms(), None);
}

#[test]
fn same_time_is_idempotent_and_rewind_does_not_mutate() {
    let mut line = Line::new(ORDER, RECIPE, vec![switch(10, 1, false)]).unwrap();
    line.advance_to(10).unwrap();
    let at_boundary = line.clone();
    assert_eq!(line.snapshot().pressing, 0);
    assert_eq!(line.snapshot().in_transit, 7);
    line.advance_to(10).unwrap();
    assert!(line.advance_to(9).is_err());
    assert_eq!(line, at_boundary);
}

#[test]
fn invalid_quantities_durations_and_deadlines_fail_before_execution() {
    for (units, batch_units) in [(0, 1), (4, 0), (9, 2)] {
        assert!(Line::new(Order { units, batch_units }, RECIPE, vec![]).is_err());
    }
    for recipe in [
        Recipe {
            press_batch_ms: 0,
            ..RECIPE
        },
        Recipe {
            transport_ms: 0,
            ..RECIPE
        },
        Recipe {
            assembly_batch_ms: 0,
            ..RECIPE
        },
        Recipe {
            transport_ms: u64::MAX,
            ..RECIPE
        },
    ] {
        assert!(Line::new(ORDER, recipe, vec![]).is_err());
    }
    assert!(Line::new(ORDER, RECIPE, vec![switch(u64::MAX, 1, true)]).is_err());
}

#[test]
fn estimate_matches_finishing_without_future_commands_for_either_bottleneck() {
    let cmds = vec![
        switch(7, 1, false),
        switch(19, 2, true),
        switch(36, 3, false),
        switch(37, 4, true),
        switch(71, 5, false),
        switch(96, 6, true),
    ];
    // For each observation, rebuild a line that knows only the prefix of the
    // command stream, then actually drain it. Do not use ETA in this reference.
    for p in [1, 5, 13, 27] {
        for a in [1, 5, 13, 27] {
            let recipe = Recipe {
                press_batch_ms: p,
                transport_ms: 7,
                assembly_batch_ms: a,
            };
            let mut all = Line::new(ORDER, recipe, cmds.clone()).unwrap();
            for t in 0..=275 {
                all.advance_to(t).unwrap();
                let prefix = cmds.iter().copied().filter(|cmd| cmd.at_ms <= t).collect();
                let mut known = Line::new(ORDER, recipe, prefix).unwrap();
                known.advance_to(t).unwrap();
                assert_eq!(all.snapshot(), known.snapshot());
                while let Some(next) = known.next_event_ms() {
                    known.advance_to(next).unwrap();
                }
                let expected = known
                    .completed_at_ms()
                    .map_or(Delivery::PressPowerOff, Delivery::At);
                assert_eq!(all.snapshot().delivery, expected, "p={p} a={a} t={t}");
            }
        }
    }
}
