use mw_river::{inflow_per_s, step_cascade, Reservoir, Season, Step, SEASON_S};

fn make_dam(
    capacity: u64,
    water: u64,
    eco_per_s: u64,
    turbine_per_s: u64,
    power_full: u64,
) -> Reservoir {
    Reservoir {
        capacity,
        water,
        silt: 0,
        silt_rem: 0,
        eco_per_s,
        turbine_per_s,
        power_full,
    }
}

#[test]
fn season_alternates_and_scales_inflow() {
    assert_eq!(Season::at(0), Season::Wet);
    assert_eq!(Season::at(SEASON_S - 1), Season::Wet);
    assert_eq!(Season::at(SEASON_S), Season::Dry);
    assert_eq!(Season::at(2 * SEASON_S - 1), Season::Dry);
    assert_eq!(Season::at(2 * SEASON_S), Season::Wet);
    assert_eq!(Season::at(3 * SEASON_S), Season::Dry);

    assert_eq!(inflow_per_s(20, 0), 30);
    assert_eq!(inflow_per_s(20, SEASON_S), 10);
    assert_eq!(inflow_per_s(5, 0), 7);
    assert_eq!(inflow_per_s(5, SEASON_S), 2);
    assert_eq!(inflow_per_s(0, 0), 0);
    assert_eq!(inflow_per_s(0, SEASON_S), 0);

    // Saturating multiply in wet season must not panic.
    let wet_max = inflow_per_s(u64::MAX, 0);
    let dry_max = inflow_per_s(u64::MAX, SEASON_S);
    assert_eq!(wet_max, u64::MAX / 2);
    assert_eq!(dry_max, u64::MAX / 2);
}

#[test]
fn single_reservoir_water_conservation_and_bounds() {
    let mut dam = make_dam(1_000, 300, 5, 40, 4);
    let demands = [0, 20, 80, 200, 400];

    for sec in 0..300u64 {
        let inflow = inflow_per_s(18, sec);
        let demand = demands[(sec as usize) % demands.len()];
        let before = dam.water;
        let step = dam.step(inflow, demand);

        assert_eq!(
            before + inflow,
            dam.water + step.released + step.spilled,
            "water not conserved at second {sec}"
        );
        assert!(dam.water <= dam.usable());
        assert!(step.released <= dam.turbine_per_s);
        assert!(step.released >= dam.eco_per_s.min(before + inflow).min(dam.turbine_per_s));
        assert!(dam.level_permille() <= 1_000);
    }
}

#[test]
fn high_water_yields_more_power_and_spills_when_full() {
    let mut high = make_dam(1_000, 950, 2, 50, 4);
    let mut low = make_dam(1_000, 150, 2, 50, 4);

    assert!(high.level_permille() > low.level_permille());
    let s_high = high.step(100, 60);
    let s_low = low.step(100, 60);

    assert!(s_high.released < s_low.released);
    assert!(s_high.spilled > 0);
    assert_eq!(s_low.spilled, 0);

    // Zero power_full with no eco floor releases nothing when demand is given.
    let mut unpowered = make_dam(500, 200, 0, 50, 0);
    assert_eq!(unpowered.step(0, 100), Step::default());
    assert_eq!(unpowered.water, 200);
}

#[test]
fn silt_caps_at_half_capacity_and_dredge_restores_usable() {
    let mut dam = make_dam(1_001, 0, 0, 0, 0);

    // 499 inflow leaves remainder without creating silt.
    dam.step(499, 0);
    assert_eq!((dam.silt, dam.silt_rem), (0, 499));
    // 1 more inflow tips over 500 and creates 1 silt.
    dam.step(1, 0);
    assert_eq!((dam.silt, dam.silt_rem), (1, 0));
    assert_eq!(dam.usable(), 1_000);

    // Huge inflow caps silt at capacity / 2 = 500.
    let overflow_step = dam.step(400_000, 0);
    assert_eq!(dam.silt, 500);
    assert_eq!(dam.usable(), 501);
    assert_eq!(dam.water, 501);
    assert!(overflow_step.spilled > 0);

    // Partial and full dredging restore usable room.
    assert_eq!(dam.dredge(120), 120);
    assert_eq!(dam.silt, 380);
    assert_eq!(dam.usable(), 621);
    assert_eq!(dam.dredge(1_000), 380);
    assert_eq!(dam.silt, 0);
    assert_eq!(dam.usable(), 1_001);
    assert_eq!(dam.dredge(50), 0);
}

#[test]
fn cascade_chain_and_confluence_conserve_total_water() {
    // Chain: 0 -> 1 -> 2 -> None
    let mut chain = [
        make_dam(1_000, 900, 5, 40, 4),
        make_dam(800, 600, 4, 35, 4),
        make_dam(600, 300, 3, 30, 4),
    ];
    let down = [Some(1), Some(2), None];
    let mean = [30, 999, 999]; // downstream means ignored because they have upstream
    let demand = [100, 80, 60];

    for sec in [0u64, 1, SEASON_S, SEASON_S + 1] {
        let before: [u64; 3] = [chain[0].water, chain[1].water, chain[2].water];
        let root_in = inflow_per_s(mean[0], sec);
        let steps = step_cascade(&mut chain, &down, &mean, sec, &demand);

        let out0 = steps[0].released + steps[0].spilled;
        let out1 = steps[1].released + steps[1].spilled;
        let out2 = steps[2].released + steps[2].spilled;

        assert_eq!(before[0] + root_in, chain[0].water + out0);
        assert_eq!(before[1] + out0, chain[1].water + out1);
        assert_eq!(before[2] + out1, chain[2].water + out2);

        let total_before: u64 = before.iter().sum();
        let total_after: u64 = chain.iter().map(|d| d.water).sum();
        assert_eq!(total_before + root_in, total_after + out2);
    }

    // Confluence: 0 -> 2 and 1 -> 2
    let mut fork = [
        make_dam(500, 480, 2, 20, 4),
        make_dam(500, 470, 2, 20, 4),
        make_dam(1_000, 100, 5, 40, 4),
    ];
    let before_sum: u64 = fork.iter().map(|d| d.water).sum();
    let root_in = inflow_per_s(20, 0) + inflow_per_s(10, 0);
    let steps = step_cascade(
        &mut fork,
        &[Some(2), Some(2), None],
        &[20, 10, 500],
        0,
        &[40, 40, 50],
    );
    let combined_in = steps[0].released + steps[0].spilled + steps[1].released + steps[1].spilled;
    assert_eq!(
        100 + combined_in,
        fork[2].water + steps[2].released + steps[2].spilled
    );
    let after_sum: u64 = fork.iter().map(|d| d.water).sum();
    assert_eq!(
        before_sum + root_in,
        after_sum + steps[2].released + steps[2].spilled
    );
}

#[test]
fn cascade_handles_invalid_links_and_short_slices() {
    assert!(step_cascade(&mut [], &[], &[], 0, &[]).is_empty());

    // Self-link (0 -> 0), backward link (1 -> 0), and out-of-range link (2 -> 99) are ignored.
    let mut dams = [
        make_dam(500, 100, 0, 10, 2),
        make_dam(500, 100, 0, 10, 2),
        make_dam(500, 100, 0, 10, 2),
    ];
    let steps = step_cascade(
        &mut dams,
        &[Some(0), Some(0), Some(99)],
        &[10, 20, 30],
        0,
        &[0, 0, 0],
    );
    assert_eq!(steps.len(), 3);
    assert_eq!(dams[0].water, 100 + inflow_per_s(10, 0));
    assert_eq!(dams[1].water, 100 + inflow_per_s(20, 0));
    assert_eq!(dams[2].water, 100 + inflow_per_s(30, 0));

    // Short slices default missing entries to None / 0 / 0.
    let mut short = [make_dam(500, 100, 2, 10, 4), make_dam(500, 100, 2, 10, 4)];
    let s = step_cascade(&mut short, &[Some(1)], &[10], 0, &[]);
    assert_eq!(s.len(), 2);
    assert_eq!(
        short[0].water,
        100 + inflow_per_s(10, 0) - s[0].released - s[0].spilled
    );
    assert_eq!(
        short[1].water,
        100 + s[0].released + s[0].spilled - s[1].released - s[1].spilled
    );
}

#[test]
fn cascade_is_deterministic_across_full_season_cycle() {
    let run = || {
        let mut dams = [
            make_dam(2_000, 1_000, 4, 60, 6),
            make_dam(1_500, 750, 3, 50, 5),
        ];
        let mut total_power = [0u64; 2];
        let mut total_out = 0u64;
        let mut total_in = 0u64;
        for sec in 0..(2 * SEASON_S) {
            total_in += inflow_per_s(24, sec);
            let steps = step_cascade(&mut dams, &[Some(1), None], &[24, 0], sec, &[90, 70]);
            total_power[0] += steps[0].power;
            total_power[1] += steps[1].power;
            total_out += steps[1].released + steps[1].spilled;
        }
        (dams, total_power, total_in, total_out)
    };

    let (dams_a, power_a, in_a, out_a) = run();
    let (dams_b, power_b, in_b, out_b) = run();
    assert_eq!(dams_a, dams_b);
    assert_eq!(power_a, power_b);
    assert_eq!((in_a, out_a), (in_b, out_b));

    let final_water: u64 = dams_a.iter().map(|d| d.water).sum();
    assert_eq!(1_750 + in_a, final_water + out_a);
}

#[test]
fn zero_capacity_and_saturating_inflow_do_not_panic() {
    let mut zero = make_dam(0, 0, 0, 10, 4);
    assert_eq!(zero.usable(), 0);
    assert_eq!(zero.level_permille(), 0);
    let s = zero.step(50, 0);
    assert_eq!(s.spilled, 50);
    assert_eq!(zero.water, 0);
    assert_eq!(zero.silt, 0);

    let mut near_max = make_dam(1_000, u64::MAX - 5, 0, 10, 4);
    let s_max = near_max.step(100, 0);
    assert!(s_max.spilled > 0);
    assert!(near_max.water <= near_max.usable());
}
