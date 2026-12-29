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
fn telemetry_snapshot_round_trips_within_64_bytes() {
    use super::super::telemetry::TELEMETRY_WIRE_BYTES;
    use mw_fleet::TelemetryView;
    let base_view = VehicleView {
        key: 7,
        revision: 2,
        core: Some([0, 1, 0]),
        heading: Heading::North,
        driver: Some(42),
        levers: [0.5, -0.25, 0.75],
        pose: mw_motion::Pose {
            at: [10.0, 120.0, -5.0],
            turn: mw_motion::Quat::IDENTITY,
            velocity: [0.0, 1.0, -20.0],
            spin: [0.0; 3],
        },
        blocks: None,
        telemetry: None,
    };
    let snap = TelemetryView {
        mass: 188.7,
        ias: 24.35,
        tas: 28.60,
        aoa_deg: 6.45,
        rho_air: 0.0260,
        draft: 1.89,
        freeboard: 1.11,
        displacement: 188.7,
        flood_pct: 0.35,
        flood_mass: 42.4,
        gm_transverse: 2.46,
        gm_longitudinal: 11.20,
        stall_warn: true,
        capsize_warn: false,
        asleep: false,
        com: [0.0, 1.25, -0.61],
        col: [0.0, 2.50, 0.50],
        cot: [0.0, 1.80, -3.20],
        cob: [0.0, 0.94, 0.0],
        cod: [0.0, 1.50, 0.15],
        total_lift: 1480.0,
        total_drag: 120.5,
        total_thrust: 372.0,
        total_buoyancy: 0.0,
        takeoff: None,
        heat: 0.0,
        buoyant: 0.0,
    };
    let without = encode_frame(&VehicleFrame {
        vehicles: vec![base_view.clone()],
        ..VehicleFrame::default()
    });
    let mut with_view = base_view.clone();
    with_view.telemetry = Some(snap);
    let with = encode_frame(&VehicleFrame {
        vehicles: vec![with_view],
        ..VehicleFrame::default()
    });
    // `Some` 相比 `None` 多出 63 字节；加上 `Option` 存在标记共 64 字节 <= 64 字节预算。
    let extra_with_tag = (with.len() - without.len()) + 1;
    assert_eq!(extra_with_tag, TELEMETRY_WIRE_BYTES);
    assert!(extra_with_tag <= 64);

    let decoded = decode_frame(&with).unwrap();
    let got = decoded.vehicles[0].telemetry.expect("telemetry decoded");
    assert!((got.mass - snap.mass).abs() <= 0.1);
    assert!((got.ias - snap.ias).abs() <= 0.01);
    assert!((got.tas - snap.tas).abs() <= 0.01);
    assert!((got.aoa_deg - snap.aoa_deg).abs() <= 0.01);
    assert!((got.rho_air - snap.rho_air).abs() <= 0.0001);
    assert!((got.draft - snap.draft).abs() <= 0.01);
    assert!((got.freeboard - snap.freeboard).abs() <= 0.01);
    assert!((got.displacement - snap.displacement).abs() <= 0.1);
    assert!((got.flood_pct - snap.flood_pct).abs() <= 1e-4);
    assert!((got.flood_mass - snap.flood_mass).abs() <= 0.1);
    assert!((got.gm_transverse - snap.gm_transverse).abs() <= 0.01);
    assert!((got.gm_longitudinal - snap.gm_longitudinal).abs() <= 0.01);
    assert_eq!(got.stall_warn, snap.stall_warn);
    assert_eq!(got.capsize_warn, snap.capsize_warn);
    assert_eq!(got.asleep, snap.asleep);
    for (a, b) in [
        (got.com, snap.com),
        (got.col, snap.col),
        (got.cot, snap.cot),
        (got.cob, snap.cob),
        (got.cod, snap.cod),
    ] {
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() <= 0.01);
        }
    }
    assert!((got.total_lift - snap.total_lift).abs() <= 0.5);
    assert!((got.total_drag - snap.total_drag).abs() <= 0.5);
    assert!((got.total_thrust - snap.total_thrust).abs() <= 0.5);
    assert!((got.total_buoyancy - snap.total_buoyancy).abs() <= 0.5);
    assert_eq!(got.takeoff, None);

    // 飞艇多带气囊热度和浮重比，只多 4 字节。
    let mut airship = base_view.clone();
    airship.telemetry = Some(TelemetryView {
        heat: 0.6125,
        buoyant: 1.042,
        ..snap
    });
    let airship = encode_frame(&VehicleFrame {
        vehicles: vec![airship],
        ..VehicleFrame::default()
    });
    assert_eq!(airship.len(), with.len() + 4);
    let got = decode_frame(&airship).unwrap().vehicles[0]
        .telemetry
        .unwrap();
    assert!((got.heat - 0.6125).abs() <= 1e-4);
    assert!((got.buoyant - 1.042).abs() <= 1e-3);
    let status = got.to_status(64.0);
    assert_eq!((status.heat, status.buoyant), (got.heat, got.buoyant));

    // 飞机多带一个起飞速度，只多 2 字节。
    let mut plane = base_view;
    plane.telemetry = Some(TelemetryView {
        takeoff: Some(27.53),
        ..snap
    });
    let plane = encode_frame(&VehicleFrame {
        vehicles: vec![plane],
        ..VehicleFrame::default()
    });
    assert_eq!(plane.len(), with.len() + 2);
    let got = decode_frame(&plane).unwrap().vehicles[0].telemetry.unwrap();
    assert!((got.takeoff.unwrap() - 27.53).abs() <= 0.01);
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

#[test]
fn armor_deltas_survive_round_trip_and_reject_tampered_meta() {
    use mw_fleet::{
        pack_armor_delta, ArmorDeltaView, ArmorState, ArmorSyncTracker, CellDamage, SeamId,
        SpaceKey,
    };

    let mut tracker = ArmorSyncTracker::new();
    let mut state = ArmorState::new();
    state.set_cell_damage(
        [1, 0, 2],
        CellDamage {
            dent_q: -240,
            strain_q: 90,
            normal_offset: [0.0, 0.98, 0.2],
        },
    );
    state.mark_seam_severed(SeamId(3));
    let delta = tracker.drain_delta(&mut state).expect("non-empty delta");
    let view: ArmorDeltaView = pack_armor_delta(SpaceKey(11), &delta);
    let frame = VehicleFrame {
        now_ms: 2048,
        dim: "base:overworld".into(),
        armor_deltas: vec![view],
        ..VehicleFrame::default()
    };
    assert_eq!(decode_frame(&encode_frame(&frame)).unwrap(), frame);

    // 篡改元数据修订号必须被拒绝。
    let mut bad_rev = frame.clone();
    bad_rev.armor_deltas[0].rev += 1;
    assert!(decode_frame(&encode_frame(&bad_rev)).is_err());

    // 完好空帧不携带任何装甲增量条目。
    let empty = VehicleFrame::default();
    assert!(decode_frame(&encode_frame(&empty))
        .unwrap()
        .armor_deltas
        .is_empty());
}

#[test]
fn oversized_armor_does_not_discard_the_vehicle_reply() {
    use mw_fleet::{pack_armor_delta, ArmorState, ArmorSyncTracker, CellDamage, SpaceKey};

    let mut state = ArmorState::new();
    let mut frame = VehicleFrame {
        now_ms: 123,
        driving: Some(7),
        ..Default::default()
    };
    for i in 0..7709 {
        state.set_cell_damage(
            [0, i / 100, i % 100],
            CellDamage {
                dent_q: -1,
                strain_q: 1,
                normal_offset: [0.0; 3],
            },
        );
        if i >= 7707 {
            let delta = ArmorSyncTracker::new().full_snapshot(&state).unwrap();
            frame
                .armor_deltas
                .push(pack_armor_delta(SpaceKey(7709 - i as u32), &delta));
        }
    }
    assert!(frame.armor_deltas[0].payload.len() <= MAX_ARMOR_DELTA_BYTES);
    assert!(frame.armor_deltas[1].payload.len() > MAX_ARMOR_DELTA_BYTES);
    frame.armor_deltas.reverse();
    let got = decode_frame(&encode_frame(&frame)).unwrap();
    assert_eq!(got.now_ms, frame.now_ms);
    assert_eq!(got.driving, frame.driving);
    assert_eq!(got.armor_deltas, frame.armor_deltas[1..]);
    assert!(got.told.unwrap().contains("未能同步"));
}
