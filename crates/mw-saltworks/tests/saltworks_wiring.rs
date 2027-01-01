use mw_saltworks::{
    adsorption, Adsorption, Deposit, Liquor, Order, ACID_PER_REGENERATION, GYPSUM_AT, SALT_AT,
    SEAWATER_BATCH,
};
use std::fmt::Debug;

fn assert_value_traits<T: Copy + Clone + Debug + PartialEq + Eq + Send + Sync + 'static>() {}

fn add_deposits(a: Deposit, b: Deposit) -> Deposit {
    Deposit {
        gypsum: a.gypsum + b.gypsum,
        salt: a.salt + b.salt,
    }
}

fn evaporate_steps(initial: Liquor, targets: &[u32]) -> (Liquor, Deposit) {
    targets
        .iter()
        .copied()
        .fold((initial, Deposit::default()), |(liq, acc), target| {
            let (next, dep) = liq.evaporate(target);
            (next, add_deposits(acc, dep))
        })
}

#[test]
fn public_constants_and_type_bounds_match_contract() {
    assert_eq!(SEAWATER_BATCH, 8_000);
    assert_eq!(GYPSUM_AT, 3);
    assert_eq!(SALT_AT, 10);
    assert_eq!(ACID_PER_REGENERATION, 200);
    const { assert!(GYPSUM_AT < SALT_AT) };

    assert_value_traits::<Liquor>();
    assert_value_traits::<Deposit>();
    assert_value_traits::<Order>();
    assert_value_traits::<Adsorption>();
    assert_eq!(Deposit::default(), Deposit { gypsum: 0, salt: 0 });

    const SEA: Liquor = Liquor::sea(SEAWATER_BATCH);
    const LITHIUM: Adsorption = adsorption(Order::LithiumFirst);
    const MAGNESIUM: Adsorption = adsorption(Order::MagnesiumFirst);
    assert!(SEA.reaches(1));
    assert_eq!(LITHIUM.eluate_ml, 500);
    assert_eq!(MAGNESIUM.eluate_ml, 250);
}

#[test]
fn reaches_checks_exact_concentration_boundaries_and_avoids_u32_overflow() {
    let sea = Liquor::sea(SEAWATER_BATCH);
    assert!(sea.reaches(0));
    assert!(sea.reaches(1));
    assert!(!sea.reaches(2));

    let just_below_gypsum = Liquor {
        seawater: 9_000,
        volume: 3_001,
    };
    let at_gypsum = Liquor {
        seawater: 9_000,
        volume: 3_000,
    };
    assert!(!just_below_gypsum.reaches(GYPSUM_AT));
    assert!(at_gypsum.reaches(GYPSUM_AT));

    let just_below_salt = Liquor {
        seawater: 8_000,
        volume: 801,
    };
    let at_salt = Liquor {
        seawater: 8_000,
        volume: 800,
    };
    assert!(!just_below_salt.reaches(SALT_AT));
    assert!(at_salt.reaches(SALT_AT));

    // Product times * volume exceeds u32::MAX; u64 widening keeps comparison exact.
    let huge = Liquor {
        seawater: u32::MAX,
        volume: 2,
    };
    assert!(!huge.reaches(u32::MAX));
    assert!(huge.reaches(u32::MAX / 2));

    let empty = Liquor::sea(0);
    assert!(empty.reaches(0));
    assert!(empty.reaches(GYPSUM_AT));
    assert!(empty.reaches(SALT_AT));
    assert!(empty.reaches(u32::MAX));
}

#[test]
fn evaporate_never_increases_volume_and_is_idempotent_at_target() {
    let sea = Liquor::sea(SEAWATER_BATCH);
    let (unchanged, dep) = sea.evaporate(SEAWATER_BATCH + 5_000);
    assert_eq!(unchanged, sea);
    assert_eq!(dep, Deposit::default());

    let (same, dep_same) = sea.evaporate(SEAWATER_BATCH);
    assert_eq!(same, sea);
    assert_eq!(dep_same, Deposit::default());

    let (concentrated, first) = sea.evaporate(800);
    assert_eq!(first, Deposit { gypsum: 1, salt: 4 });
    let (raised, dep_raised) = concentrated.evaporate(4_000);
    assert_eq!(raised, concentrated);
    assert_eq!(dep_raised, Deposit::default());

    let (repeat, dep_repeat) = concentrated.evaporate(800);
    assert_eq!(repeat, concentrated);
    assert_eq!(dep_repeat, Deposit::default());
}

#[test]
fn solute_is_conserved_and_step_splitting_is_path_independent() {
    let sea = Liquor::sea(3 * SEAWATER_BATCH);
    let direct = sea.evaporate(1_200);
    assert_eq!(direct.0.seawater, sea.seawater);
    assert_eq!(direct.0.volume, 1_200);
    assert_eq!(
        direct.1,
        Deposit {
            gypsum: 3,
            salt: 12
        }
    );

    let two_step = evaporate_steps(sea, &[6_000, 1_200]);
    assert_eq!(two_step, direct);

    let fine_targets: Vec<u32> = (0..=228).map(|i| 24_000 - i * 100).collect();
    let fine_step = evaporate_steps(sea, &fine_targets);
    assert_eq!(fine_step, direct);

    // Non-monotonic target mixed in must not change state or duplicate deposits.
    let noisy = evaporate_steps(sea, &[12_000, 20_000, 8_000, 10_000, 2_400, 1_200, 5_000]);
    assert_eq!(noisy, direct);
}

#[test]
fn crystallization_follows_exact_threshold_crossing_and_integer_truncation() {
    let (at_gypsum_edge, dep_g) = Liquor::sea(9_000).evaporate(3_000);
    assert_eq!(at_gypsum_edge.volume, 3_000);
    assert_eq!(dep_g, Deposit { gypsum: 1, salt: 0 });
    let (to_salt_edge, dep_s) = at_gypsum_edge.evaporate(900);
    assert_eq!(to_salt_edge.volume, 900);
    assert_eq!(dep_s, Deposit { gypsum: 0, salt: 4 });

    // Below one full seawater batch, gypsum truncates to 0 while salt still truncates from 4x.
    let (_, half_batch) = Liquor::sea(SEAWATER_BATCH / 2).evaporate(100);
    assert_eq!(half_batch, Deposit { gypsum: 0, salt: 2 });

    let (_, quarter_batch) = Liquor::sea(SEAWATER_BATCH / 4).evaporate(100);
    assert_eq!(quarter_batch, Deposit { gypsum: 0, salt: 1 });

    let (_, tiny) = Liquor::sea(1_999).evaporate(100);
    assert_eq!(tiny, Deposit::default());

    // Starting already at gypsum threshold skips gypsum and only drops salt later.
    let pre_gypsum = Liquor {
        seawater: SEAWATER_BATCH,
        volume: SEAWATER_BATCH / GYPSUM_AT,
    };
    assert!(pre_gypsum.reaches(GYPSUM_AT));
    let (_, only_salt) = pre_gypsum.evaporate(500);
    assert_eq!(only_salt, Deposit { gypsum: 0, salt: 4 });

    // Starting already at salt threshold produces no further deposits.
    let pre_salt = Liquor {
        seawater: SEAWATER_BATCH,
        volume: SEAWATER_BATCH / SALT_AT,
    };
    assert!(pre_salt.reaches(SALT_AT));
    let (drained, none) = pre_salt.evaporate(0);
    assert_eq!(
        drained,
        Liquor {
            seawater: SEAWATER_BATCH,
            volume: 0
        }
    );
    assert_eq!(none, Deposit::default());
}

#[test]
fn evaporate_to_zero_and_zero_solute_handle_degenerate_inputs() {
    let (dry, dep) = Liquor::sea(SEAWATER_BATCH).evaporate(0);
    assert_eq!(
        dry,
        Liquor {
            seawater: SEAWATER_BATCH,
            volume: 0
        }
    );
    assert_eq!(dep, Deposit { gypsum: 1, salt: 4 });

    let (still_dry, dep_again) = dry.evaporate(0);
    assert_eq!(still_dry, dry);
    assert_eq!(dep_again, Deposit::default());

    let (empty_after, empty_dep) = Liquor::sea(0).evaporate(0);
    assert_eq!(empty_after, Liquor::sea(0));
    assert_eq!(empty_dep, Deposit::default());
}

#[test]
fn adsorption_order_tradeoff_and_determinism() {
    let first = adsorption(Order::LithiumFirst);
    let after = adsorption(Order::MagnesiumFirst);

    assert_eq!(
        first,
        Adsorption {
            eluate_ml: 500,
            needs_acid: true,
        }
    );
    assert_eq!(
        after,
        Adsorption {
            eluate_ml: 250,
            needs_acid: false,
        }
    );
    assert_eq!(first.eluate_ml, after.eluate_ml * 2);
    assert!(first.needs_acid);
    assert!(!after.needs_acid);
    assert_ne!(first, after);

    // Repeated calls yield identical results.
    for _ in 0..8 {
        assert_eq!(adsorption(Order::LithiumFirst), first);
        assert_eq!(adsorption(Order::MagnesiumFirst), after);
        assert_eq!(
            Liquor::sea(SEAWATER_BATCH).evaporate(500),
            (
                Liquor {
                    seawater: SEAWATER_BATCH,
                    volume: 500
                },
                Deposit { gypsum: 1, salt: 4 }
            )
        );
    }
}
