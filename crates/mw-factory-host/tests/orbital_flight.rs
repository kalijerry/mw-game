//! 勘测火箭带回坐标图；采矿火箭的矿、无人机和往返梭分两批落回发射台。

mod hall_kit;
mod range_kit;

use range_kit::{Range, DOCK, PAD};

#[test]
fn a_survey_brings_back_charts_and_a_miner_brings_back_two_batches() {
    let mut r = Range::built();
    r.give(DOCK, "rocket_survey", 1);
    r.give(PAD, "propellant_can", 40);
    r.0.run(240_000);
    assert_eq!(r.0.output(DOCK, "clump_chart_a"), 4);
    assert_eq!(r.0.output(DOCK, "clump_chart_d"), 2);
}

#[test]
fn a_miner_lands_in_two_batches() {
    let mut r = Range::built();
    r.give(DOCK, "rocket_miner_b_heavy", 1);
    r.give(PAD, "propellant_can", 32);
    // 开过去 20 秒，加注十几秒，倒数 10 秒，任务 600 秒。
    r.0.run(680_000);
    assert_eq!(r.0.output(DOCK, "ore_chunk_clump_b"), 48);
    assert_eq!(r.0.output(DOCK, "station_shuttle"), 1);
    r.0.run(120_000);
    assert_eq!(r.0.output(DOCK, "ore_chunk_clump_b"), 96);
    assert_eq!(r.0.output(DOCK, "vehicle_drone_used"), 4);
    assert_eq!(r.0.output(DOCK, "station_shuttle"), 2);
}

#[test]
fn station_docks_out_of_order_and_waits_for_both_supplies() {
    let mut r = Range::built();
    let send = |r: &mut Range, key, cans| {
        r.give(DOCK, key, 1);
        r.give(PAD, "propellant_can", cans);
        r.0.run(300_000);
    };
    let station = |r: &Range| r.0.state.launch_view(PAD).unwrap().state.orbit;
    send(&mut r, "orb_crystal_ship", 6);
    send(&mut r, "orb_power_ship", 6);
    send(&mut r, "orb_ice_ship", 6);
    for (ship, sample) in [
        ("orb_lab_ship", "orb_blank"),
        ("orb_grid_ship", "orb_voltage"),
        ("orb_air_ship", "orb_pressure"),
        ("orb_hub_ship", "orb_datum"),
    ] {
        assert!(!station(&r).ready());
        assert_eq!(r.0.output(DOCK, "orb_crystal"), 0);
        send(&mut r, ship, 32);
        assert_eq!(r.0.output(DOCK, sample), 1);
    }
    assert!(station(&r).ready());
    assert_eq!(r.0.output(DOCK, "orb_crystal"), 4);
    send(&mut r, "orb_fiber_ship", 6);
    assert_eq!(r.0.output(DOCK, "orb_fiber"), 8);
    send(&mut r, "orb_alloy_ship", 6);
    assert_eq!(r.0.output(DOCK, "orb_alloy"), 0);
    assert_eq!(station(&r).power, 1);
    send(&mut r, "orb_ice_ship", 6);
    assert_eq!(r.0.output(DOCK, "orb_alloy"), 2);
    assert_eq!(station(&r).power, 0);
    assert_eq!(station(&r).oxygen, 1);
}
