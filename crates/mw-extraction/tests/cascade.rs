use mw_extraction::{kept_ppm, purity_ppm, split, Affinity, Cascade, Error, Extractant, PPM};

/// 独立推导用的示例：基准酸度 1000 下，甲的分配比 2，乙的分配比 0.5。
const PAIR: [Affinity<'static>; 2] = [
    Affinity {
        element: "a",
        d_milli: 2000,
    },
    Affinity {
        element: "b",
        d_milli: 500,
    },
];

const SOLVENT: Extractant<'static> = Extractant {
    reference_acid_mm: 1000,
    acid_order: 3,
    loss_ul_per_l: 1500,
    affinities: &PAIR,
};

fn cascade(extraction: u16, scrub: u16) -> Cascade {
    Cascade {
        extraction_stages: extraction,
        scrub_stages: scrub,
        phase_ratio_milli: 1000,
        feed_acid_mm: 1000,
        scrub_acid_mm: 1000,
    }
}

const FEED: [(&str, u64); 2] = [("a", 7000), ("b", 7000)];

#[test]
fn two_stages_match_the_hand_calculation() {
    // E=2 时留在水相 1/(1+2+4)=1/7；E=0.5 时 1/(1+0.5+0.25)=4/7。
    let out = split(&SOLVENT, &cascade(2, 0), &FEED).unwrap();
    assert_eq!(out.extract, [("a", 6000), ("b", 3000)]);
    assert_eq!(out.raffinate, [("a", 1000), ("b", 4000)]);
    assert_eq!(kept_ppm(PPM, 3), PPM / 4);
}

#[test]
fn more_scrubbing_trades_yield_for_purity() {
    let plain = split(&SOLVENT, &cascade(6, 0), &FEED).unwrap();
    let washed = split(&SOLVENT, &cascade(6, 3), &FEED).unwrap();
    assert!(purity_ppm(&washed.extract, "a") > purity_ppm(&plain.extract, "a"));
    assert!(washed.extract[0].1 < plain.extract[0].1);
    for out in [plain, washed] {
        for (e, r) in out.extract.iter().zip(&out.raffinate) {
            assert_eq!(e.1 + r.1, 7000);
        }
    }
}

#[test]
fn acid_holds_elements_in_water() {
    let mut sour = cascade(4, 0);
    sour.feed_acid_mm = 2000;
    let mild = split(&SOLVENT, &cascade(4, 0), &FEED).unwrap();
    let out = split(&SOLVENT, &sour, &FEED).unwrap();
    assert!(out.extract[0].1 < mild.extract[0].1);
}

#[test]
fn extreme_settings_stay_in_range() {
    let mut wild = cascade(60, 60);
    wild.phase_ratio_milli = u32::MAX;
    wild.feed_acid_mm = 1;
    wild.scrub_acid_mm = u32::MAX;
    let out = split(&SOLVENT, &wild, &[("a", u64::MAX)]).unwrap();
    assert_eq!(out.extract[0].1 + out.raffinate[0].1, u64::MAX);
}

#[test]
fn bad_settings_are_refused() {
    assert_eq!(split(&SOLVENT, &cascade(0, 0), &FEED), Err(Error::Stages));
    assert_eq!(split(&SOLVENT, &cascade(61, 0), &FEED), Err(Error::Stages));
    let mut dry = cascade(1, 0);
    dry.phase_ratio_milli = 0;
    assert_eq!(split(&SOLVENT, &dry, &FEED), Err(Error::Zero));
    let feed = [("a", 1), ("c", 1)];
    assert_eq!(
        split(&SOLVENT, &cascade(1, 0), &feed),
        Err(Error::Unknown(1))
    );
}

#[test]
fn longer_cascades_hold_and_lose_solvent_in_proportion() {
    assert_eq!(cascade(10, 0).solvent_holdup_ml(1000), 5000);
    assert_eq!(cascade(10, 10).solvent_holdup_ml(1000), 10000);
    assert_eq!(SOLVENT.solvent_loss_ml(2000), 3);
    assert_eq!(SOLVENT.solvent_loss_ml(1), 1);
}
