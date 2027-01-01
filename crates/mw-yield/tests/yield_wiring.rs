use mw_yield::{
    batches_for, grade, Batch, Factor, Reading, Scale, ALIGNMENT, CLEANLINESS, PRECISION,
};

static OVER_FULL: Scale = Scale {
    factor: Factor::Overlay,
    steps: &[(5, 1250), (1, 1001)],
};

static EMPTY_SCALE: Scale = Scale {
    factor: Factor::Overlay,
    steps: &[],
};

static ZERO_SHARE: Scale = Scale {
    factor: Factor::Overlay,
    steps: &[(1, 0)],
};

static OVERLAY_HALF: Scale = Scale {
    factor: Factor::Overlay,
    steps: &[(4, 1000), (2, 750), (1, 500)],
};

fn read(scale: &'static Scale, value: u32) -> Reading {
    Reading { scale, value }
}

fn expected(good: u32, scrap: u32, limit: Option<Factor>) -> Option<Batch> {
    Some(Batch { good, scrap, limit })
}

#[test]
fn precision_and_alignment_step_boundaries() {
    for (value, share) in [
        (0, Some(750)),
        (1, Some(875)),
        (2, Some(1000)),
        (3, Some(1000)),
        (u32::MAX, Some(1000)),
    ] {
        assert_eq!(PRECISION.permille(value), share);
    }

    assert_eq!(
        grade(8, &[read(&PRECISION, 0)]),
        expected(6, 2, Some(Factor::Precision))
    );
    assert_eq!(
        grade(8, &[read(&PRECISION, 1)]),
        expected(7, 1, Some(Factor::Precision))
    );
    assert_eq!(grade(8, &[read(&PRECISION, 2)]), expected(8, 0, None));

    for (value, share) in [
        (0, None),
        (54, None),
        (55, Some(750)),
        (69, Some(750)),
        (70, Some(875)),
        (89, Some(875)),
        (90, Some(1000)),
        (100, Some(1000)),
        (u32::MAX, Some(1000)),
    ] {
        assert_eq!(ALIGNMENT.permille(value), share);
    }
    assert_eq!(grade(8, &[read(&ALIGNMENT, 54)]), None);
    assert_eq!(
        grade(8, &[read(&ALIGNMENT, 55)]),
        expected(6, 2, Some(Factor::Precision))
    );
    assert_eq!(
        grade(8, &[read(&ALIGNMENT, 70)]),
        expected(7, 1, Some(Factor::Precision))
    );
    assert_eq!(grade(8, &[read(&ALIGNMENT, 90)]), expected(8, 0, None));
}

#[test]
fn custom_scale_clamping_empty_and_zero_share() {
    assert_eq!(OVER_FULL.permille(10), Some(1000));
    assert_eq!(OVER_FULL.permille(1), Some(1000));
    assert_eq!(OVER_FULL.permille(0), None);
    assert_eq!(grade(12, &[read(&OVER_FULL, 5)]), expected(12, 0, None));
    assert_eq!(
        grade(12, &[read(&OVER_FULL, 1), read(&CLEANLINESS, 95)]),
        expected(10, 2, Some(Factor::Cleanliness))
    );

    assert_eq!(EMPTY_SCALE.permille(0), None);
    assert_eq!(EMPTY_SCALE.permille(u32::MAX), None);
    assert_eq!(grade(8, &[read(&EMPTY_SCALE, 10)]), None);

    assert_eq!(ZERO_SHARE.permille(1), Some(0));
    assert_eq!(grade(8, &[read(&ZERO_SHARE, 1)]), None);
    assert_eq!(
        grade(8, &[read(&CLEANLINESS, 99), read(&ZERO_SHARE, 1)]),
        None
    );
}

#[test]
fn empty_readings_and_zero_nominal() {
    assert_eq!(grade(0, &[]), None);
    assert_eq!(grade(0, &[read(&CLEANLINESS, 99)]), None);
    assert_eq!(grade(0, &[read(&PRECISION, 2), read(&ALIGNMENT, 90)]), None);
    assert_eq!(grade(5, &[]), expected(5, 0, None));
    assert_eq!(grade(u32::MAX, &[]), expected(u32::MAX, 0, None));
}

#[test]
fn floor_rounding_and_conservation_across_nominals() {
    let cases = [
        (read(&CLEANLINESS, 99), 1000_u64, Factor::Cleanliness),
        (read(&CLEANLINESS, 95), 875_u64, Factor::Cleanliness),
        (read(&CLEANLINESS, 90), 750_u64, Factor::Cleanliness),
        (read(&PRECISION, 1), 875_u64, Factor::Precision),
        (read(&ALIGNMENT, 55), 750_u64, Factor::Precision),
        (read(&OVERLAY_HALF, 1), 500_u64, Factor::Overlay),
    ];

    for (reading, share, factor) in cases {
        for nominal in 1_u32..=32 {
            let expected_good = (u64::from(nominal) * share / 1000) as u32;
            let result = grade(nominal, &[reading]);
            if expected_good == 0 {
                assert_eq!(result, None);
            } else {
                let batch = result.expect("non-zero expected yield should start");
                assert_eq!(batch.good, expected_good);
                assert_eq!(batch.good + batch.scrap, nominal);
                if expected_good < nominal {
                    assert_eq!(batch.limit, Some(factor));
                } else {
                    assert_eq!(batch.limit, None);
                }
            }
        }
    }
}

#[test]
fn large_nominal_avoids_overflow_and_conserves_total() {
    let full = grade(u32::MAX, &[read(&CLEANLINESS, 99)]).unwrap();
    assert_eq!(
        full,
        Batch {
            good: u32::MAX,
            scrap: 0,
            limit: None
        }
    );

    for (reading, share, factor) in [
        (read(&CLEANLINESS, 95), 875_u64, Factor::Cleanliness),
        (read(&PRECISION, 0), 750_u64, Factor::Precision),
        (read(&OVERLAY_HALF, 1), 500_u64, Factor::Overlay),
    ] {
        let batch = grade(u32::MAX, &[reading]).unwrap();
        let expected_good = (u64::from(u32::MAX) * share / 1000) as u32;
        assert_eq!(batch.good, expected_good);
        assert_eq!(batch.good.checked_add(batch.scrap), Some(u32::MAX));
        assert_eq!(batch.limit, Some(factor));
    }
}

#[test]
fn tie_breaking_keeps_first_limiting_factor_and_preserves_counts() {
    let first_clean = grade(8, &[read(&CLEANLINESS, 90), read(&OVERLAY_HALF, 2)]).unwrap();
    let first_overlay = grade(8, &[read(&OVERLAY_HALF, 2), read(&CLEANLINESS, 90)]).unwrap();

    assert_eq!(first_clean.good, 6);
    assert_eq!(first_clean.scrap, 2);
    assert_eq!(first_clean.limit, Some(Factor::Cleanliness));

    assert_eq!(first_overlay.good, first_clean.good);
    assert_eq!(first_overlay.scrap, first_clean.scrap);
    assert_eq!(first_overlay.limit, Some(Factor::Overlay));

    let precision_tie = grade(8, &[read(&PRECISION, 1), read(&CLEANLINESS, 95)]);
    assert_eq!(precision_tie, expected(7, 1, Some(Factor::Precision)));
}

#[test]
fn distinct_minimum_is_order_invariant_and_deterministic() {
    let a = read(&CLEANLINESS, 95);
    let b = read(&PRECISION, 1);
    let c = read(&ALIGNMENT, 90);
    let d = read(&OVERLAY_HALF, 1);

    let rotations = [
        [a, b, c, d],
        [b, c, d, a],
        [c, d, a, b],
        [d, a, b, c],
        [d, c, b, a],
    ];
    let want = expected(5, 5, Some(Factor::Overlay));
    for readings in rotations {
        let first = grade(10, &readings);
        let second = grade(10, &readings);
        assert_eq!(first, want);
        assert_eq!(second, first);
    }
}

#[test]
fn below_minimum_reading_short_circuits_any_combination() {
    let ok_clean = read(&CLEANLINESS, 99);
    let ok_align = read(&ALIGNMENT, 90);
    let bad_clean = read(&CLEANLINESS, 89);
    let bad_align = read(&ALIGNMENT, 54);

    assert_eq!(grade(16, &[bad_clean, ok_align]), None);
    assert_eq!(grade(16, &[ok_clean, bad_align]), None);
    assert_eq!(grade(16, &[ok_clean, bad_clean, ok_align]), None);
}

#[test]
fn batches_for_exact_remainder_zero_and_u64_bounds() {
    assert_eq!(batches_for(0, 0), None);
    assert_eq!(batches_for(0, 1), Some(0));
    assert_eq!(batches_for(0, u32::MAX), Some(0));

    assert_eq!(batches_for(12, 4), Some(3));
    assert_eq!(batches_for(13, 4), Some(4));
    assert_eq!(batches_for(u64::MAX, 1), Some(u64::MAX));

    let max_good = u32::MAX;
    let count = batches_for(u64::MAX, max_good).unwrap();
    assert_eq!(count, u64::MAX.div_ceil(u64::from(max_good)));
    assert!(u128::from(count) * u128::from(max_good) >= u128::from(u64::MAX));
    assert!(u128::from(count - 1) * u128::from(max_good) < u128::from(u64::MAX));
}

#[test]
fn grade_to_batches_for_wiring_meets_demand_minimally() {
    let readings = [read(&CLEANLINESS, 95), read(&ALIGNMENT, 55)];
    let batch = grade(10, &readings).unwrap();
    assert_eq!(batch.good, 7);
    assert_eq!(batch.scrap, 3);
    assert_eq!(batch.limit, Some(Factor::Precision));

    for want in [1_u64, 7, 8, 21, 22, 100, 1000] {
        let count = batches_for(want, batch.good).unwrap();
        assert_eq!(batches_for(want, batch.good), Some(count));
        assert!(count * u64::from(batch.good) >= want);
        assert!((count - 1) * u64::from(batch.good) < want);
    }
}
