use mw_instrument::stock::{self, Band, Purpose, BANDS, FULL};
use mw_instrument::{
    Drive, Effect, Interlock, Knobs, Process, Quantity, Range, ReadError, Regulator, Sensor,
};

const ALL_QUANTITIES: [Quantity; 3] = [Quantity::Temperature, Quantity::Pressure, Quantity::Flow];
const ALL_RANGES: [Range; 3] = [Range::Low, Range::Mid, Range::High];
const fn knobs(gain: u8, integral: u8, damping: u8) -> Knobs {
    Knobs {
        gain,
        integral,
        damping,
    }
}
const ALL_PROCESSES: [(Process, Knobs); 4] = [
    (Process::Cooling, knobs(7, 4, 2)),
    (Process::Distilling, knobs(3, 6, 5)),
    (Process::Electrolysis, knobs(4, 3, 7)),
    (Process::Kiln, knobs(2, 7, 3)),
];

#[test]
fn sensor_catalog_top_reach_and_error_precedence() {
    assert_eq!(Drive::Pneumatic.reach(), 16);
    assert_eq!(Drive::Electric.reach(), 256);

    let expected_tops = [
        (Quantity::Temperature, [200, 800, 2_000]),
        (Quantity::Pressure, [600, 4_000, 25_000]),
        (Quantity::Flow, [100, 1_000, 10_000]),
    ];

    for (quantity, tops) in expected_tops {
        for (range, expected_top) in ALL_RANGES.into_iter().zip(tops) {
            let electric = Sensor {
                quantity,
                range,
                drive: Drive::Electric,
            };
            assert_eq!(electric.top(), expected_top);
            assert_eq!(electric.read(0, 256, true), Ok(0));
            assert_eq!(electric.read(expected_top, 256, true), Ok(expected_top));
            assert_eq!(
                electric.read(expected_top + 1, 256, true),
                Err(ReadError::OverRange { top: expected_top })
            );
            // Precedence: NoPower > TooFar > OverRange.
            assert_eq!(
                electric.read(expected_top + 1, 257, false),
                Err(ReadError::NoPower)
            );
            assert_eq!(
                electric.read(expected_top + 1, 257, true),
                Err(ReadError::TooFar { reach: 256 })
            );

            let pneumatic = Sensor {
                quantity,
                range,
                drive: Drive::Pneumatic,
            };
            assert_eq!(pneumatic.read(expected_top, 16, false), Ok(expected_top));
            assert_eq!(
                pneumatic.read(expected_top + 1, 17, false),
                Err(ReadError::TooFar { reach: 16 })
            );
        }
    }
}

#[test]
fn sensor_quantization_step_is_one_percent_of_range() {
    for quantity in ALL_QUANTITIES {
        let low = Sensor {
            quantity,
            range: Range::Low,
            drive: Drive::Pneumatic,
        };
        let high = Sensor {
            quantity,
            range: Range::High,
            drive: Drive::Electric,
        };
        let low_step = low.top() / 100;
        let high_step = high.top() / 100;
        assert!(high_step > low_step);

        for actual in 0..=low.top() {
            let low_read = low.read(actual, 0, false).unwrap();
            let high_read = high.read(actual, 0, true).unwrap();
            assert_eq!(low_read % low_step, 0);
            assert_eq!(high_read % high_step, 0);
            assert!(actual - low_read < low_step);
            assert!(actual - high_read < high_step);
        }
    }
}

#[test]
fn regulator_all_processes_ideal_overshoot_and_clamping() {
    for (process, ideal) in ALL_PROCESSES {
        let reg = Regulator {
            process,
            knobs: ideal,
        };
        assert_eq!(reg.ripple(), 20);

        let over = Regulator {
            process,
            knobs: knobs(ideal.gain + 1, ideal.integral, ideal.damping),
        };
        let under = Regulator {
            process,
            knobs: knobs(ideal.gain - 1, ideal.integral, ideal.damping),
        };
        assert_eq!(over.ripple(), 90);
        assert_eq!(under.ripple(), 60);
        assert!(over.ripple() > under.ripple());

        // Out-of-range knob values clamp at 9.
        let clamped = Regulator {
            process,
            knobs: knobs(9, 9, 9),
        };
        let overflow = Regulator {
            process,
            knobs: knobs(u8::MAX, 42, 100),
        };
        assert_eq!(overflow.ripple(), clamped.ripple());
    }
}

#[test]
fn interlock_thresholds_and_effect_rates() {
    assert_eq!(Effect::Steady.rates(), (1150, 900));
    assert_eq!(Effect::Plain.rates(), (1000, 1000));
    assert_eq!(Effect::Degraded.rates(), (850, 1100));
    assert_eq!(Effect::Tripped.rates(), (0, 0));

    let wide = Interlock { trip: 1_000 };
    assert_eq!(wide.judge(0), Effect::Steady);
    assert_eq!(wide.judge(80), Effect::Steady);
    assert_eq!(wide.judge(81), Effect::Plain);
    assert_eq!(wide.judge(250), Effect::Plain);
    assert_eq!(wide.judge(251), Effect::Degraded);
    assert_eq!(wide.judge(1_000), Effect::Degraded);
    assert_eq!(wide.judge(1_001), Effect::Tripped);

    // Trip line takes priority over Steady/Plain/Degraded.
    let strict = Interlock { trip: 20 };
    assert_eq!(strict.judge(20), Effect::Steady);
    assert_eq!(strict.judge(21), Effect::Tripped);
    assert_eq!(Interlock { trip: 0 }.judge(20), Effect::Tripped);
}

#[test]
fn regulator_run_wires_sensor_errors_and_interlock() {
    let electric = Sensor {
        quantity: Quantity::Pressure,
        range: Range::Mid,
        drive: Drive::Electric,
    };
    let pneumatic = Sensor {
        quantity: Quantity::Flow,
        range: Range::Low,
        drive: Drive::Pneumatic,
    };
    let trip = Interlock { trip: 200 };

    for (process, ideal) in ALL_PROCESSES {
        let steady = Regulator {
            process,
            knobs: ideal,
        };
        assert_eq!(
            steady.run(&electric, 2_000, 256, true, trip),
            Ok(Effect::Steady)
        );
        assert_eq!(
            steady.run(&electric, 2_000, 256, false, trip),
            Err(ReadError::NoPower)
        );
        assert_eq!(
            steady.run(&electric, 2_000, 257, true, trip),
            Err(ReadError::TooFar { reach: 256 })
        );
        assert_eq!(
            steady.run(&electric, 4_001, 10, true, trip),
            Err(ReadError::OverRange { top: 4_000 })
        );
        assert_eq!(
            steady.run(&pneumatic, 50, 16, false, trip),
            Ok(Effect::Steady)
        );
        assert_eq!(
            steady.run(&pneumatic, 50, 17, false, trip),
            Err(ReadError::TooFar { reach: 16 })
        );

        let wild = Regulator {
            process,
            knobs: knobs(9, 9, 9),
        };
        assert_eq!(
            wild.run(&pneumatic, 50, 4, false, trip),
            Ok(Effect::Tripped)
        );
    }
}

#[test]
fn stock_percent_and_strength_handle_zero_and_large_u64() {
    assert_eq!(stock::percent(0, 0), 0);
    assert_eq!(stock::percent(10, 0), 0);
    assert_eq!(stock::percent(u64::MAX, 0), 0);
    assert_eq!(stock::strength(0, 0), 0);
    assert_eq!(stock::strength(u64::MAX, 0), 0);

    assert_eq!(stock::percent(u64::MAX, u64::MAX), 100);
    assert_eq!(stock::strength(u64::MAX, u64::MAX), FULL);
    assert_eq!(stock::strength(1, u64::MAX), 1);
    assert_eq!(stock::percent(1, u64::MAX), 0);
    assert_eq!(stock::percent(u64::MAX, 1_000), 100);
    assert_eq!(stock::strength(u64::MAX, 1_000), FULL);

    let cap = 1_000_000_000_000_u64;
    let mut prev = (0, 0);
    for step in 0..=20_u64 {
        let held = cap / 20 * step;
        let cur = (stock::percent(held, cap), stock::strength(held, cap));
        assert!(cur.0 >= prev.0 && cur.1 >= prev.1);
        prev = cur;
    }
    assert_eq!(prev, (100, FULL));
}

#[test]
fn stock_bands_hysteresis_and_end_to_end_determinism() {
    let b = |purpose, low, high| Band { purpose, low, high };
    assert_eq!(
        BANDS,
        [
            b(Purpose::Refill, 50, 90),
            b(Purpose::Refill, 10, 90),
            b(Purpose::Spare, 20, 50),
            b(Purpose::Spare, 50, 80),
        ]
    );

    let refill = BANDS[0];
    assert!(refill.next(false, 50));
    assert!(!refill.next(false, 51));
    assert!(refill.next(true, 89));
    assert!(!refill.next(true, 90));
    assert!(BANDS[0].next(false, 30) && !BANDS[1].next(false, 30));

    let spare = BANDS[2];
    assert!(spare.next(false, 50) && !spare.next(false, 49));
    assert!(spare.next(true, 21) && !spare.next(true, 20));

    // Wire stock sensor -> band gate -> regulator -> effect rates, twice for determinism.
    let cap = 200_u64;
    let levels = [0_u64, 1, 20, 100, 150, 179, 180, 120, 99, 10, 0, 250];
    let sensor = Sensor {
        quantity: Quantity::Temperature,
        range: Range::High,
        drive: Drive::Electric,
    };
    let regulator = Regulator {
        process: Process::Kiln,
        knobs: ALL_PROCESSES[3].1,
    };
    let trip = Interlock { trip: 500 };

    let run_cycle = || {
        let mut on = false;
        levels
            .into_iter()
            .map(|held| {
                let pct = stock::percent(held, cap);
                let sig = stock::strength(held, cap);
                on = refill.next(on, pct);
                let rates = if on {
                    regulator
                        .run(&sensor, 1_100, 120, true, trip)
                        .map(Effect::rates)
                } else {
                    Ok((0, 0))
                };
                (sig, on, rates)
            })
            .collect::<Vec<_>>()
    };

    let first = run_cycle();
    assert_eq!(first, run_cycle());
    assert_eq!(first[0], (0, true, Ok((1150, 900))));
    assert_eq!(first[6], (14, false, Ok((0, 0))));
    assert_eq!(first[11], (FULL, false, Ok((0, 0))));
}
