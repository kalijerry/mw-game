use mw_extraction::{
    kept_ppm, purity_ppm, split, Affinity, Cascade, Error, Extractant, Split, MAX_STAGES, PPM,
};

const fn aff(element: &'static str, d_milli: u32) -> Affinity<'static> {
    Affinity { element, d_milli }
}

const BASE_AFFINITIES: [Affinity<'static>; 3] =
    [aff("alpha", 2000), aff("beta", 500), aff("inert", 0)];

const BASE_SOLVENT: Extractant<'static> = Extractant {
    reference_acid_mm: 1000,
    acid_order: 3,
    loss_ul_per_l: 2500,
    affinities: &BASE_AFFINITIES,
};

fn base_cascade(extraction_stages: u16, scrub_stages: u16) -> Cascade {
    Cascade {
        extraction_stages,
        scrub_stages,
        phase_ratio_milli: 1000,
        feed_acid_mm: 1000,
        scrub_acid_mm: 1000,
    }
}

fn check_mass(feed: &[(&str, u64)], out: &Split<'_>) {
    for (idx, &(_, amount)) in feed.iter().enumerate() {
        assert_eq!(out.extract[idx].1 + out.raffinate[idx].1, amount);
    }
}

#[test]
fn check_and_split_reject_invalid_boundaries_in_order() {
    let feed = [("alpha", 100), ("missing", 200)];
    let mut bad_feed_acid = base_cascade(1, 1);
    bad_feed_acid.feed_acid_mm = 0;
    let mut bad_scrub_acid = base_cascade(1, 1);
    bad_scrub_acid.scrub_acid_mm = 0;
    let mut bad_ratio = base_cascade(1, 1);
    bad_ratio.phase_ratio_milli = 0;

    let bad_cases = [
        (base_cascade(1, MAX_STAGES + 1), Error::Stages),
        (base_cascade(0, 0), Error::Stages),
        (bad_feed_acid, Error::Zero),
        (bad_scrub_acid, Error::Zero),
        (bad_ratio, Error::Zero),
    ];
    for (cascade, expected) in bad_cases {
        assert_eq!(cascade.check(), Err(expected));
        assert_eq!(split(&BASE_SOLVENT, &cascade, &feed), Err(expected));
    }

    assert_eq!(base_cascade(1, 0).check(), Ok(()));
    assert_eq!(base_cascade(MAX_STAGES, MAX_STAGES).check(), Ok(()));
    assert_eq!(
        split(&BASE_SOLVENT, &base_cascade(1, 0), &[("x", 1), ("y", 1)]),
        Err(Error::Unknown(0))
    );
    assert_eq!(
        split(
            &BASE_SOLVENT,
            &base_cascade(1, 0),
            &[("alpha", 1), ("beta", 2), ("z", 3)]
        ),
        Err(Error::Unknown(2))
    );

    let empty = split(&BASE_SOLVENT, &base_cascade(1, 0), &[]).unwrap();
    assert!(empty.extract.is_empty() && empty.raffinate.is_empty());
    assert_eq!(split(&BASE_SOLVENT, &bad_ratio, &[]), Err(Error::Zero));
}

#[test]
fn kept_ppm_exact_identities_and_saturation() {
    for stages in 0..=12 {
        assert_eq!(kept_ppm(0, stages), PPM);
    }
    for factor in [0, 1, 500_000, PPM, 10 * PPM, u64::MAX] {
        assert_eq!(kept_ppm(factor, 0), PPM);
    }
    for stages in 1..=7 {
        assert_eq!(kept_ppm(PPM, stages), PPM / (u64::from(stages) + 1));
    }
    assert_eq!(kept_ppm(u64::MAX, 1), 0);
    assert_eq!(kept_ppm(u64::MAX, MAX_STAGES), 0);
}

#[test]
fn extraction_and_scrub_exact_hand_calculation_and_inert_element() {
    let unit_affinities = [aff("unit", 1000), aff("inert", 0)];
    let solvent = Extractant {
        reference_acid_mm: 500,
        acid_order: 2,
        loss_ul_per_l: 0,
        affinities: &unit_affinities,
    };
    let cascade = Cascade {
        extraction_stages: 1,
        scrub_stages: 1,
        phase_ratio_milli: 1000,
        feed_acid_mm: 500,
        scrub_acid_mm: 500,
    };
    // E = 1 for extraction (loaded = 1/2) and scrub (held = 1/2), so share = 1/4.
    let feed = [("unit", 8000), ("inert", 3500), ("unit", 4000)];
    let out = split(&solvent, &cascade, &feed).unwrap();
    assert_eq!(out.extract, [("unit", 2000), ("inert", 0), ("unit", 1000)]);
    assert_eq!(
        out.raffinate,
        [("unit", 6000), ("inert", 3500), ("unit", 3000)]
    );
    assert_eq!(purity_ppm(&out.extract, "unit"), PPM as u32);
    assert_eq!(purity_ppm(&out.extract, "inert"), 0);
    assert_eq!(purity_ppm(&out.raffinate, "unit"), 720_000);
    assert_eq!(purity_ppm(&out.raffinate, "inert"), 280_000);
}

#[test]
fn purity_ppm_handles_empty_zero_and_absent_streams() {
    assert_eq!(purity_ppm(&[], "alpha"), 0);
    assert_eq!(purity_ppm(&[("alpha", 0), ("beta", 0)], "alpha"), 0);
    assert_eq!(purity_ppm(&[("alpha", 50), ("beta", 50)], "gamma"), 0);
    assert_eq!(purity_ppm(&[("alpha", 1), ("beta", 3)], "alpha"), 250_000);
    assert_eq!(
        purity_ppm(&[("alpha", 1), ("beta", 2), ("alpha", 1)], "alpha"),
        500_000
    );
}

#[test]
fn zero_acid_order_ignores_feed_and_scrub_acidity() {
    let solvent = Extractant {
        acid_order: 0,
        ..BASE_SOLVENT
    };
    let feed = [("alpha", 10_000), ("beta", 10_000), ("inert", 10_000)];
    let reference = split(&solvent, &base_cascade(3, 2), &feed).unwrap();
    for (feed_acid_mm, scrub_acid_mm) in [(1, 1), (250, 4000), (u32::MAX, u32::MAX)] {
        let varied = Cascade {
            feed_acid_mm,
            scrub_acid_mm,
            ..base_cascade(3, 2)
        };
        assert_eq!(split(&solvent, &varied, &feed).unwrap(), reference);
    }
}

#[test]
fn extreme_parameters_and_solvent_helpers_clamp_without_overflow() {
    let wild_affinities = [aff("heavy", u32::MAX)];
    let wild_solvent = Extractant {
        reference_acid_mm: u32::MAX,
        acid_order: u8::MAX,
        loss_ul_per_l: u32::MAX,
        affinities: &wild_affinities,
    };
    let wild_cascade = Cascade {
        extraction_stages: MAX_STAGES,
        scrub_stages: MAX_STAGES,
        phase_ratio_milli: u32::MAX,
        feed_acid_mm: 1,
        scrub_acid_mm: u32::MAX,
    };
    let out = split(&wild_solvent, &wild_cascade, &[("heavy", u64::MAX)]).unwrap();
    assert_eq!(out.extract[0].1 + out.raffinate[0].1, u64::MAX);

    assert_eq!(wild_cascade.solvent_holdup_ml(0), 0);
    let _ = wild_cascade.solvent_holdup_ml(u64::MAX);
    let mut zero_ratio = base_cascade(4, 2);
    zero_ratio.phase_ratio_milli = 0;
    assert_eq!(zero_ratio.solvent_holdup_ml(1000), 0);

    let exact_solvent = Extractant {
        loss_ul_per_l: 1000,
        ..BASE_SOLVENT
    };
    assert_eq!(exact_solvent.solvent_loss_ml(0), 0);
    assert_eq!(exact_solvent.solvent_loss_ml(1000), 1);
    assert_eq!(exact_solvent.solvent_loss_ml(1001), 2);
    assert_eq!(
        wild_solvent.solvent_loss_ml(u64::MAX),
        u64::MAX.div_ceil(1_000_000)
    );
    let lossless = Extractant {
        loss_ul_per_l: 0,
        ..exact_solvent
    };
    assert_eq!(lossless.solvent_loss_ml(u64::MAX), 0);
}

#[test]
fn monotonicity_and_conservation_across_cascade_controls() {
    let feed = [("alpha", 100_000), ("beta", 100_000), ("inert", 100_000)];

    let mut prev = 0;
    for stages in 1..=10 {
        let out = split(&BASE_SOLVENT, &base_cascade(stages, 0), &feed).unwrap();
        assert!(out.extract[0].1 >= prev);
        prev = out.extract[0].1;
        check_mass(&feed, &out);
    }

    let unwashed = split(&BASE_SOLVENT, &base_cascade(6, 0), &feed).unwrap();
    check_mass(&feed, &unwashed);
    let mut prev_scrub = 0;
    for scrub in 1..=10 {
        let out = split(&BASE_SOLVENT, &base_cascade(6, scrub), &feed).unwrap();
        assert!(out.extract[0].1 < unwashed.extract[0].1);
        assert!(out.extract[0].1 >= prev_scrub);
        prev_scrub = out.extract[0].1;
        check_mass(&feed, &out);
    }

    let mut prev = 0;
    for ratio in [250, 500, 1000, 2000, 4000] {
        let mut c = base_cascade(4, 1);
        c.phase_ratio_milli = ratio;
        let out = split(&BASE_SOLVENT, &c, &feed).unwrap();
        assert!(out.extract[0].1 >= prev);
        prev = out.extract[0].1;
    }

    let mut prev_feed = u64::MAX;
    let mut prev_scrub = u64::MAX;
    for acid in [500, 1000, 1500, 2000, 4000] {
        let mut cf = base_cascade(4, 1);
        cf.feed_acid_mm = acid;
        let out_f = split(&BASE_SOLVENT, &cf, &feed).unwrap();
        assert!(out_f.extract[0].1 <= prev_feed);
        prev_feed = out_f.extract[0].1;

        let mut cs = base_cascade(4, 2);
        cs.scrub_acid_mm = acid;
        let out_s = split(&BASE_SOLVENT, &cs, &feed).unwrap();
        assert!(out_s.extract[0].1 <= prev_scrub);
        prev_scrub = out_s.extract[0].1;
    }
}

#[test]
fn determinism_affinity_order_and_chained_conservation() {
    let reversed = [BASE_AFFINITIES[2], BASE_AFFINITIES[1], BASE_AFFINITIES[0]];
    let reversed_solvent = Extractant {
        affinities: &reversed,
        ..BASE_SOLVENT
    };
    let feed = [("beta", 12_345), ("alpha", 0), ("alpha", 67_890)];
    let cascade = base_cascade(4, 2);

    let first = split(&BASE_SOLVENT, &cascade, &feed).unwrap();
    assert_eq!(split(&BASE_SOLVENT, &cascade, &feed).unwrap(), first);
    assert_eq!(split(&reversed_solvent, &cascade, &feed).unwrap(), first);
    assert_eq!(
        (first.extract[1], first.raffinate[1]),
        (("alpha", 0), ("alpha", 0))
    );
    assert_eq!((first.extract[0].0, first.extract[2].0), ("beta", "alpha"));

    let dup_affinities = [
        aff("alpha", 2000),
        aff("alpha", 1),
        BASE_AFFINITIES[1],
        BASE_AFFINITIES[2],
    ];
    let dup_solvent = Extractant {
        affinities: &dup_affinities,
        ..BASE_SOLVENT
    };
    assert_eq!(split(&dup_solvent, &cascade, &feed).unwrap(), first);

    let pass2 = split(&BASE_SOLVENT, &cascade, &first.raffinate).unwrap();
    for (idx, &(_, initial)) in feed.iter().enumerate() {
        assert_eq!(
            first.extract[idx].1 + pass2.extract[idx].1 + pass2.raffinate[idx].1,
            initial
        );
    }
}
