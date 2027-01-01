use std::collections::BTreeSet;

use mw_plating::{plan, Fault, Part, Rack, STEP_MS};

fn floor_with(rinses: usize, seal: bool, step: i32) -> Option<Part> {
    match step {
        -3 => Some(Part::Degrease),
        -2 => Some(Part::Pickle),
        -1 => Some(Part::Rinse),
        s if s >= 1 && s as usize <= rinses => Some(Part::Rinse),
        s if seal && s as usize == rinses + 1 => Some(Part::Seal),
        _ => None,
    }
}

fn line<'a>(
    rinses: usize,
    seal: bool,
    hoists: &'a [i32],
) -> impl Fn(i32, bool) -> Option<Part> + 'a {
    move |step, above| {
        if above {
            hoists.contains(&step).then_some(Part::Hoist)
        } else {
            floor_with(rinses, seal, step)
        }
    }
}

#[test]
fn pretreatment_requires_exact_sequence_and_part_kinds() {
    for missing in [-3, -2, -1] {
        let res = plan(false, |step, above| {
            if !above && step == missing {
                return None;
            }
            line(1, false, &[0])(step, above)
        });
        assert_eq!(res, Err(Fault::Pretreatment), "missing step {missing}");
    }

    let swapped_degrease_pickle = |step: i32, above: bool| match (above, step) {
        (true, 0) => Some(Part::Hoist),
        (false, -3) => Some(Part::Pickle),
        (false, -2) => Some(Part::Degrease),
        (false, -1) => Some(Part::Rinse),
        (false, 1) => Some(Part::Rinse),
        _ => None,
    };
    assert_eq!(
        plan(false, swapped_degrease_pickle),
        Err(Fault::Pretreatment)
    );

    let swapped_outer = |step: i32, above: bool| match (above, step) {
        (true, 0) => Some(Part::Hoist),
        (false, -3) => Some(Part::Rinse),
        (false, -2) => Some(Part::Pickle),
        (false, -1) => Some(Part::Degrease),
        (false, 1) => Some(Part::Rinse),
        _ => None,
    };
    assert_eq!(plan(false, swapped_outer), Err(Fault::Pretreatment));

    for wrong in [Part::Seal, Part::Hoist, Part::Degrease] {
        let res = plan(false, |step, above| {
            if !above && step == -1 {
                return Some(wrong);
            }
            line(1, false, &[0])(step, above)
        });
        assert_eq!(res, Err(Fault::Pretreatment), "wrong part {wrong:?} at -1");
    }

    let with_extra_upstream = |step: i32, above: bool| {
        if !above && step <= -4 {
            return Some(Part::Degrease);
        }
        line(1, false, &[0])(step, above)
    };
    assert_eq!(
        plan(false, with_extra_upstream),
        Ok(Rack {
            travel_ms: 10 * STEP_MS,
            water_permille: 1000,
        })
    );
}

#[test]
fn rinse_stage_count_clamps_at_three_and_stops_at_gaps() {
    assert_eq!(
        plan(false, line(2, false, &[0])),
        Ok(Rack {
            travel_ms: 12 * STEP_MS,
            water_permille: 250,
        })
    );
    assert_eq!(
        plan(false, line(2, false, &[-3, 2])),
        Ok(Rack {
            travel_ms: 6 * STEP_MS,
            water_permille: 250,
        })
    );

    // Four consecutive rinses are capped at three stages.
    assert_eq!(
        plan(false, line(4, false, &[0])),
        Ok(Rack {
            travel_ms: 14 * STEP_MS,
            water_permille: 125,
        })
    );
    assert_eq!(plan(true, line(4, false, &[0])), Err(Fault::Seal));
    assert_eq!(
        plan(true, line(3, true, &[0])),
        Ok(Rack {
            travel_ms: 16 * STEP_MS,
            water_permille: 125,
        })
    );

    // A gap at step 1 yields Fault::Rinse even when step 2 has a rinse tank.
    let gap_at_one = |step: i32, above: bool| {
        if !above && step == 1 {
            return None;
        }
        if !above && step == 2 {
            return Some(Part::Rinse);
        }
        line(1, false, &[0])(step, above)
    };
    assert_eq!(plan(false, gap_at_one), Err(Fault::Rinse));

    // A gap at step 2 ends the rinse chain after stage 1.
    let gap_at_two = |step: i32, above: bool| {
        if !above && step == 2 {
            return None;
        }
        if !above && step == 3 {
            return Some(Part::Rinse);
        }
        line(1, false, &[0])(step, above)
    };
    assert_eq!(
        plan(false, gap_at_two),
        Ok(Rack {
            travel_ms: 10 * STEP_MS,
            water_permille: 1000,
        })
    );
    assert_eq!(plan(true, gap_at_two), Err(Fault::Seal));

    // Non-rinse parts at step 1 are rejected as Fault::Rinse.
    for wrong in [Part::Degrease, Part::Pickle, Part::Seal, Part::Hoist] {
        let res = plan(false, |step, above| {
            if !above && step == 1 {
                return Some(wrong);
            }
            line(1, false, &[0])(step, above)
        });
        assert_eq!(res, Err(Fault::Rinse), "wrong part {wrong:?} at step 1");
    }

    // Trailing seal tank when seal is not required does not extend travel time.
    assert_eq!(
        plan(false, line(2, true, &[0])),
        Ok(Rack {
            travel_ms: 12 * STEP_MS,
            water_permille: 250,
        })
    );
}

#[test]
fn hoists_only_count_inside_line_bounds_and_cap_at_two() {
    assert_eq!(plan(false, line(2, false, &[-4])), Err(Fault::Hoist));
    assert_eq!(plan(false, line(2, false, &[3])), Err(Fault::Hoist));
    assert_eq!(plan(true, line(2, true, &[4])), Err(Fault::Hoist));

    // Overhead non-hoist parts are ignored.
    for wrong in [Part::Degrease, Part::Pickle, Part::Rinse, Part::Seal] {
        let res = plan(false, |step, above| {
            if above {
                return (step == 0).then_some(wrong);
            }
            floor_with(1, false, step)
        });
        assert_eq!(res, Err(Fault::Hoist), "overhead {wrong:?} is not a hoist");
    }

    // Boundary hoists count; adding more than two never reduces travel below tanks * STEP_MS.
    let all_slots: Vec<i32> = (-3..=4).collect();
    for rinses in 1..=3 {
        for seal in [false, true] {
            let tanks = 3 + 1 + rinses as u64 + u64::from(seal);
            let last = rinses as i32 + i32::from(seal);
            let one = plan(seal, line(rinses, seal, &[-3])).expect("single boundary hoist");
            let two = plan(seal, line(rinses, seal, &[-3, last])).expect("two boundary hoists");
            let many = plan(seal, line(rinses, seal, &all_slots)).expect("full overhead hoists");

            assert_eq!(one.travel_ms, 2 * tanks * STEP_MS);
            assert_eq!(two.travel_ms, tanks * STEP_MS);
            assert_eq!(many, two);
            assert_eq!(one.water_permille, two.water_permille);
        }
    }
}

#[test]
fn fault_precedence_follows_line_inspection_order() {
    let only_empty = |_, _| None;
    assert_eq!(plan(true, only_empty), Err(Fault::Pretreatment));

    let pre_only = |step: i32, above: bool| {
        if !above && (-3..=-1).contains(&step) {
            return floor_with(0, false, step);
        }
        None
    };
    assert_eq!(plan(true, pre_only), Err(Fault::Rinse));

    let no_seal_no_hoist = line(2, false, &[]);
    assert_eq!(plan(true, no_seal_no_hoist), Err(Fault::Seal));

    let valid_floor_no_hoist = line(2, true, &[]);
    assert_eq!(plan(true, valid_floor_no_hoist), Err(Fault::Hoist));
}

#[test]
fn water_conservation_rounding_and_monotonicity() {
    let racks: Vec<Rack> = (1..=3)
        .map(|rinses| plan(false, line(rinses, false, &[0])).expect("valid rack"))
        .collect();
    let permilles: Vec<u32> = racks.iter().map(|r| r.water_permille).collect();
    assert_eq!(permilles, vec![1000, 250, 125]);

    for &rack in &racks {
        assert_eq!(rack.water(0), 0);
    }

    let amounts = [0u32, 1, 2, 7, 8, 9, 100, 999, 1_000, 1_001, u32::MAX];
    for &amount in &amounts {
        assert_eq!(racks[0].water(amount), amount);
        let scaled: Vec<u32> = racks.iter().map(|r| r.water(amount)).collect();
        assert!(
            scaled.windows(2).all(|w| w[0] >= w[1]),
            "non-monotone water for {amount}: {scaled:?}"
        );
        for &rack in &racks {
            let exact = u64::from(amount) * u64::from(rack.water_permille);
            let actual = u64::from(rack.water(amount)) * 1000;
            assert!(actual >= exact, "underflow for {amount} @ {rack:?}");
            assert!(actual < exact + 1000, "over-round for {amount} @ {rack:?}");
        }
    }
}

#[test]
fn planning_is_deterministic_and_ignores_floor_at_plating_slot() {
    let baseline = plan(true, line(3, true, &[-3, 4]));
    let with_center_floor = plan(true, |step, above| {
        if !above && step == 0 {
            return Some(Part::Seal);
        }
        line(3, true, &[-3, 4])(step, above)
    });
    assert_eq!(baseline, with_center_floor);

    for _ in 0..8 {
        assert_eq!(plan(false, |_, _| None), Err(Fault::Pretreatment));
        assert_eq!(plan(true, line(3, true, &[-3, 4])), baseline);
    }

    let faults: BTreeSet<Fault> = [
        Fault::Hoist,
        Fault::Pretreatment,
        Fault::Rinse,
        Fault::Seal,
        Fault::Hoist,
    ]
    .into_iter()
    .collect();
    assert_eq!(faults.len(), 4);
}
