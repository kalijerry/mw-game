//! 驾驶提示的编解码。
use super::*;

#[test]
fn the_gauge_survives_the_round_trip() {
    for power in [None, Some(0), Some(100)] {
        for bits in 0..32u8 {
            let gauge = Gauge {
                loads: bits & 1 != 0,
                unloads: bits & 2 != 0,
                plugged: bits & 4 != 0,
                fills: bits & 8 != 0,
                drains: bits & 16 != 0,
                power,
            };
            let frame = VehicleFrame {
                driving: Some(3),
                gauge,
                ..VehicleFrame::default()
            };
            assert_eq!(decode_frame(&encode_frame(&frame)).unwrap(), frame);
        }
    }
    let gauge = Gauge {
        power: Some(101),
        ..Gauge::default()
    };
    let odd = VehicleFrame {
        gauge,
        ..VehicleFrame::default()
    };
    assert!(decode_frame(&encode_frame(&odd)).is_err());
}

#[test]
fn the_riders_survive_the_round_trip_and_a_crowd_is_refused() {
    let rider = |id| RiderView {
        id,
        space: 7,
        at: [1.5, -2.25, 1e3],
        yaw_mdeg: -90_000,
    };
    let mut frame = VehicleFrame {
        riders: (0..MAX_RIDERS as u64).map(rider).collect(),
        ..VehicleFrame::default()
    };
    assert_eq!(decode_frame(&encode_frame(&frame)).unwrap(), frame);
    frame.riders.push(rider(999));
    assert!(decode_frame(&encode_frame(&frame)).is_err());
}

#[test]
fn space_falls_survive_round_trip_and_reject_non_finite() {
    use mw_fleet::SpaceFallView;

    let fall = SpaceFallView {
        id: 42,
        host: 7,
        pos: [2.25, 4.5, 10.125],
        vel: [0.0, -3.5, 0.25],
        cells: vec![
            ([0, 0, 0], "base:sand".into()),
            ([0, 1, 0], "base:gravel".into()),
        ],
    };
    let frame = VehicleFrame {
        now_ms: 1234,
        dim: "base:overworld".into(),
        space_falls: vec![fall],
        ..VehicleFrame::default()
    };
    assert_eq!(decode_frame(&encode_frame(&frame)).unwrap(), frame);

    let mut bad = frame.clone();
    bad.space_falls[0].pos[1] = f64::NAN;
    assert!(decode_frame(&encode_frame(&bad)).is_err());
}
