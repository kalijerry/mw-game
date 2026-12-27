use mw_instrument::*;

const KILN: Sensor = Sensor {
    quantity: Quantity::Temperature,
    range: Range::High,
    drive: Drive::Electric,
};

#[test]
fn a_sensor_says_why_it_cannot_read() {
    assert_eq!(KILN.read(1_234, 100, true), Ok(1_220));
    assert_eq!(KILN.read(1_234, 100, false), Err(ReadError::NoPower));
    let near = Sensor {
        drive: Drive::Pneumatic,
        range: Range::Mid,
        ..KILN
    };
    assert_eq!(
        near.read(500, 17, false),
        Err(ReadError::TooFar { reach: 16 })
    );
    assert_eq!(
        near.read(900, 1, false),
        Err(ReadError::OverRange { top: 800 })
    );
    // 量程越合适读得越细。
    assert_eq!(near.read(155, 1, false), Ok(152));
    assert_eq!(KILN.read(155, 1, true), Ok(140));
}

#[test]
fn tuned_knobs_are_steady_and_too_much_gain_is_worst() {
    let at = |gain, integral, damping| Regulator {
        process: Process::Distilling,
        knobs: Knobs {
            gain,
            integral,
            damping,
        },
    };
    assert_eq!(at(3, 6, 5).ripple(), 20);
    assert!(at(6, 6, 5).ripple() > at(0, 6, 5).ripple());
    let loose = Interlock { trip: 1_000 };
    assert_eq!(loose.judge(at(3, 6, 5).ripple()), Effect::Steady);
    assert_eq!(loose.judge(at(9, 6, 5).ripple()), Effect::Degraded);
}

#[test]
fn a_tight_interlock_stops_where_a_loose_one_degrades() {
    let wild = 400;
    assert_eq!(Interlock { trip: 300 }.judge(wild), Effect::Tripped);
    assert_eq!(Interlock { trip: 500 }.judge(wild), Effect::Degraded);
}

#[test]
fn a_loop_without_a_reading_does_nothing() {
    let regulator = Regulator {
        process: Process::Kiln,
        knobs: Knobs::default(),
    };
    let trip = Interlock { trip: 1_000 };
    assert_eq!(
        regulator.run(&KILN, 900, 1, false, trip),
        Err(ReadError::NoPower)
    );
    assert!(regulator.run(&KILN, 900, 1, true, trip).is_ok());
}
