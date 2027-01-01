//! Integration tests verifying `mw-life-support` invariants and cross-API wiring.

use mw_life_support::{
    Device, Fitting, Outpost, Shortage, Status, Step, CAPACITY, COMFORT_LIMIT, RESERVE_SECONDS,
};

const OXYGEN_SETPOINT: u64 = CAPACITY / 60;

fn kit(devices: &[Device]) -> Fitting {
    devices
        .iter()
        .copied()
        .fold(Fitting::default(), |f, d| f.with(d, 1))
}

fn full_kit() -> Fitting {
    kit(&Device::ORDER)
}

fn device_step(device: Device) -> Step {
    Step {
        crew: 0,
        power: device.power(),
        drift: 0,
        fitting: kit(&[device]),
    }
}

fn outpost(oxygen: u64, water: u64) -> Outpost {
    Outpost {
        oxygen,
        water,
        ..Outpost::default()
    }
}

#[test]
fn unmanned_outpost_ignores_shortages_and_bounds_drift_and_ice() {
    let mut site = Outpost {
        co2: CAPACITY,
        water: CAPACITY - 1,
        heat: i64::MAX - 2,
        drawn: 10,
        carry_ms: 400,
        ..Outpost::default()
    };
    assert_eq!((site.shortage(0), site.status(0)), (None, Status::Nominal));

    // 400ms carry + 600ms => 1 full second; IceMelter skips when water + 2 > CAPACITY.
    let step = Step {
        drift: 10,
        ..device_step(Device::IceMelter)
    };
    assert_eq!(site.advance(600, &step), Status::Nominal);
    assert_eq!(
        (site.carry_ms, site.heat, site.water, site.drawn),
        (0, i64::MAX, CAPACITY - 1, 9)
    );

    // Negative extreme drift saturates at i64::MIN instead of wrapping.
    site.heat = i64::MIN + 3;
    let cold = Step {
        drift: -10,
        ..Step::default()
    };
    assert_eq!(site.advance(1_000, &cold), Status::Nominal);
    assert_eq!(site.heat, i64::MIN);
}

#[test]
fn shortage_priority_and_exact_comfort_and_co2_thresholds() {
    let mut site = Outpost {
        co2: CAPACITY,
        heat: COMFORT_LIMIT + 1,
        ..Outpost::default()
    };
    assert_eq!(site.shortage(1), Some(Shortage::Oxygen));

    site.oxygen = 1;
    assert_eq!(site.shortage(1), Some(Shortage::CarbonDioxide));

    site.co2 = CAPACITY - 1;
    assert_eq!(site.shortage(1), Some(Shortage::Water));

    site.water = 1;
    assert_eq!(site.shortage(1), Some(Shortage::Heat));
    site.heat = -COMFORT_LIMIT - 1;
    assert_eq!(site.shortage(1), Some(Shortage::Heat));
    site.heat = COMFORT_LIMIT;
    assert_eq!(site.shortage(1), None);
    site.heat = -COMFORT_LIMIT;
    assert_eq!(site.shortage(1), None);
}

#[test]
fn reserve_countdown_evacuation_and_recovery_refill() {
    let mut site = Outpost {
        heat: COMFORT_LIMIT + 1,
        ..outpost(10, 10)
    };
    let step = Step {
        crew: 1,
        ..Step::default()
    };

    assert_eq!(
        site.advance(1_000, &step),
        Status::Emergency(Shortage::Heat, RESERVE_SECONDS - 1)
    );
    assert_eq!(site.drawn, 1);

    // Run past reserve exhaustion; drawn stays capped at RESERVE_SECONDS.
    let status = site.advance(u64::from(RESERVE_SECONDS + 25) * 1_000, &step);
    assert_eq!(status, Status::Evacuate(Shortage::Oxygen));
    assert_eq!(site.drawn, RESERVE_SECONDS);

    // Restoring resources immediately yields Nominal and refills reserve by 1s/s.
    (site.oxygen, site.water, site.co2, site.heat) = (100, 100, 0, 0);
    assert_eq!(site.advance(5_000, &step), Status::Nominal);
    assert_eq!(site.drawn, RESERVE_SECONDS - 5);

    // Refill floor clamps at 0.
    let mut recovering = Outpost {
        drawn: 2,
        ..outpost(120, 120)
    };
    assert_eq!(recovering.advance(10_000, &step), Status::Nominal);
    assert_eq!(recovering.drawn, 0);
}

#[test]
fn device_power_allocation_and_fitting_saturation() {
    let saturated = Fitting::default().with(Device::BrineDryer, u32::MAX);
    assert_eq!(saturated, saturated.with(Device::BrineDryer, 50));

    // With power=15, Thermal(16)/Scrubber(24)/Electrolyzer(32) skip, Recycler(12) takes 12,
    // leaving 3 so BrineDryer(8) stays idle.
    let mut site = Outpost {
        grey: 4,
        brine: 5,
        heat: 10,
        ..outpost(10, 10)
    };
    let low_power = Step {
        crew: 0,
        power: 15,
        drift: 0,
        fitting: full_kit(),
    };
    site.advance(1_000, &low_power);
    assert_eq!(
        (site.grey, site.water, site.brine, site.heat, site.oxygen),
        (0, 13, 6, 10, 10)
    );

    // At power=16, Thermal runs first and consumes the full budget, leaving later devices idle.
    site.grey = 4;
    let thermal_budget = Step {
        power: 16,
        ..low_power
    };
    site.advance(1_000, &thermal_budget);
    assert_eq!(
        (site.heat, site.grey, site.water, site.brine),
        (7, 4, 13, 6)
    );
}

#[test]
fn thermal_clamps_to_zero_without_overshoot() {
    let step = device_step(Device::Thermal);
    for (start, expected) in [(5, 2), (2, 0), (-5, -2), (-1, 0), (0, 0)] {
        let mut site = Outpost {
            heat: start,
            ..Outpost::default()
        };
        assert_eq!(site.advance(1_000, &step), Status::Nominal);
        assert_eq!(site.heat, expected);
    }
}

#[test]
fn electrolyzer_setpoint_and_scrubber_growbay_stoichiometry() {
    let elec = device_step(Device::Electrolyzer);
    let mut at_set = Outpost {
        oxygen: OXYGEN_SETPOINT,
        water: 20,
        ..Outpost::default()
    };
    at_set.advance(1_000, &elec);
    assert_eq!((at_set.oxygen, at_set.water), (OXYGEN_SETPOINT, 20));

    let mut below = Outpost {
        oxygen: OXYGEN_SETPOINT - 1,
        water: 20,
        ..Outpost::default()
    };
    below.advance(1_000, &elec);
    assert_eq!((below.oxygen, below.water), (OXYGEN_SETPOINT + 3, 18));

    // Scrubber: 4 co2 -> 1 water + 2 carbon, carbon clamps at CAPACITY.
    let mut scrub = Outpost {
        co2: 4,
        water: 10,
        carbon: CAPACITY - 1,
        ..Outpost::default()
    };
    scrub.advance(1_000, &device_step(Device::Scrubber));
    assert_eq!((scrub.co2, scrub.water, scrub.carbon), (0, 11, CAPACITY));

    // GrowBay: 1 co2 + 1 water -> 1 oxygen + 1 grey + 1 food.
    let mut grow = Outpost {
        co2: 3,
        water: 3,
        oxygen: 5,
        ..Outpost::default()
    };
    grow.advance(1_000, &device_step(Device::GrowBay));
    assert_eq!(
        (grow.co2, grow.water, grow.oxygen, grow.grey, grow.food),
        (2, 2, 6, 1, 1)
    );
}

#[test]
fn water_loop_conserves_total_mass_across_drinking_recycling_and_drying() {
    let mut site = Outpost {
        oxygen: 500,
        water: 20,
        grey: 8,
        brine: 2,
        ..Outpost::default()
    };
    let initial_mass = site.water + site.grey + site.brine;
    let step = Step {
        crew: 1,
        power: Device::Recycler.power() + Device::BrineDryer.power(),
        drift: 0,
        fitting: kit(&[Device::Recycler, Device::BrineDryer]),
    };

    for _ in 0..200 {
        assert_eq!(site.advance(1_000, &step), Status::Nominal);
        assert_eq!(site.water + site.grey + site.brine, initial_mass);
    }
}

#[test]
fn irregular_sub_second_chunks_match_single_advance() {
    let step = Step {
        crew: 2,
        power: 128,
        drift: 4,
        fitting: full_kit(),
    };
    let initial = Outpost {
        oxygen: 150,
        water: 150,
        co2: 20,
        grey: 12,
        brine: 4,
        ..Outpost::default()
    };
    let mut whole = initial;
    let whole_status = whole.advance(120_000, &step);

    let mut chunked = initial;
    let chunks = [1, 333, 666, 999, 1_000, 2_501, 499];
    let (mut rem, mut idx) = (120_000_u64, 0_usize);
    let mut last_status = chunked.status(step.crew);
    while rem > 0 {
        let dt = chunks[idx % chunks.len()].min(rem);
        last_status = chunked.advance(dt, &step);
        rem -= dt;
        idx += 1;
    }
    assert_eq!((chunked, last_status), (whole, whole_status));
}

#[test]
fn carry_ms_rollover_handles_sub_second_boundary() {
    let mut site = Outpost {
        oxygen: 50,
        water: 50,
        carry_ms: 999,
        ..Outpost::default()
    };
    let step = Step {
        crew: 1,
        ..Step::default()
    };
    assert_eq!(site.advance(0, &step), Status::Nominal);
    assert_eq!((site.oxygen, site.carry_ms), (50, 999));
    assert_eq!(site.advance(1, &step), Status::Nominal);
    assert_eq!((site.oxygen, site.carry_ms), (49, 0));
}
