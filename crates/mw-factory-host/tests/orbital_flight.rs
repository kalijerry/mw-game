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
