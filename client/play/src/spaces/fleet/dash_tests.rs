//! `dash.rs` 单元测试：验证单机 `Status` 与联机 `TelemetryView` 遥测映射及非有限防护。
use super::dash::DashTelemetry;
use mw_fleet::{PhysicalCenters, Status, TelemetryView, VehicleTelemetry};

#[test]
fn dash_telemetry_maps_live_status_and_sanitizes_non_finite() {
    let status = Status {
        mass: 74.5,
        center: [0.0, 1.0, -0.5],
        heat: 1.5,
        buoyant: f32::NAN,
        flood: 0.25,
        takeoff: Some(28.0),
        asleep: false,
        centers: PhysicalCenters::default(),
        telemetry: VehicleTelemetry {
            ias: 30.2,
            tas: 34.8,
            aoa_deg: 11.5,
            rho_air: 0.0196,
            rho_water: 1.0,
            altitude: 160.0,
            static_margin: 1.1,
            draft: 1.9,
            freeboard: 1.1,
            displacement: 188.0,
            flood_pct: 1.8,
            flood_mass: 20.0,
            gm_transverse: -0.3,
            gm_longitudinal: f32::INFINITY,
            stall_warn: true,
            capsize_warn: true,
            total_lift: 1400.0,
            total_drag: 120.0,
            total_thrust: 600.0,
            total_buoyancy: 0.0,
            weight: 1490.0,
            ..Default::default()
        },
    };
    let dt = DashTelemetry::from_status(&status);
    assert!((dt.ias - 30.2).abs() < 1e-4);
    assert!((dt.tas - 34.8).abs() < 1e-4);
    assert!((dt.aoa_deg - 11.5).abs() < 1e-4);
    assert!((dt.rho_air - 0.0196).abs() < 1e-5);
    assert!((dt.altitude - 160.0).abs() < 1e-4);
    assert!((dt.static_margin - 1.1).abs() < 1e-4);
    assert!((dt.heat - 1.0).abs() < 1e-5);
    assert_eq!(dt.buoyant, 0.0);
    assert!((dt.flood_pct - 1.0).abs() < 1e-5);
    assert_eq!(dt.gm_longitudinal, 0.0);
    assert!(dt.stall_warn && dt.capsize_warn);
}

#[test]
fn dash_telemetry_maps_online_mirrored_telemetry_view() {
    let view = TelemetryView {
        mass: 188.7,
        ias: 12.0,
        tas: 12.5,
        aoa_deg: 2.0,
        rho_air: 0.026,
        draft: 1.89,
        freeboard: 1.11,
        displacement: 188.7,
        flood_pct: 0.35,
        flood_mass: 40.0,
        gm_transverse: 2.46,
        gm_longitudinal: 5.1,
        stall_warn: false,
        capsize_warn: true,
        com: [0.0, 1.0, 0.0],
        col: [0.0, 1.0, 1.2],
        ..Default::default()
    };
    let status = view.to_status(64.0);
    let dt = DashTelemetry::from_status(&status);
    assert!((dt.mass - 188.7).abs() < 1e-4);
    assert!((dt.draft - 1.89).abs() < 1e-4);
    assert!((dt.freeboard - 1.11).abs() < 1e-4);
    assert!((dt.displacement - 188.7).abs() < 1e-4);
    assert!((dt.flood_pct - 0.35).abs() < 1e-4);
    assert!((dt.gm_transverse - 2.46).abs() < 1e-4);
    assert!((dt.static_margin - 1.2).abs() < 1e-4);
    assert!((dt.altitude - 64.0).abs() < 1e-4);
    assert!(dt.capsize_warn && !dt.stall_warn);
}
