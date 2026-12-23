//! 载具仪表盘遥测与告警格式化单测（不依赖 GPU/窗口）。
use super::dash::{debug_vehicle_lines, format_dash, telemetry_line, warning_lines};
use crate::overlay::DashTone;
use mw_play::{Craft, Dash, DashTelemetry, Gauge};

fn sample_dash(craft: Craft, tel: DashTelemetry) -> Dash {
    Dash {
        craft,
        speed: 32.0,
        height: Some(15.0),
        hint: None,
        gauge: Gauge::default(),
        telemetry: Some(tel),
        attitude: None,
    }
}

#[test]
fn plane_stall_emits_alert_and_telemetry_line() {
    let tel = DashTelemetry {
        ias: 24.5,
        tas: 28.3,
        aoa_deg: 21.4,
        rho_air: 0.013,
        altitude: 340.0,
        static_margin: 1.15,
        stall_warn: true,
        total_lift: 1400.0,
        total_drag: 100.0,
        total_thrust: 600.0,
        weight: 1400.0,
        ..Default::default()
    };
    let lines = format_dash(&sample_dash(Craft::Plane, tel), None, "Space", "W");
    assert_eq!(lines[0].tone, DashTone::Alert);
    assert!(lines.iter().any(|l| {
        l.tone == DashTone::Telemetry
            && l.text.contains("24.5")
            && l.text.contains("28.3")
            && l.text.contains("21.4")
            && l.text.contains("50")
            && l.text.contains("340")
            && l.text.contains("+1.15")
    }));
}

#[test]
fn boat_capsize_and_flood_warnings_behave_properly() {
    let capsize = DashTelemetry {
        draft: 2.1,
        freeboard: 0.9,
        displacement: 210.0,
        flood_pct: 0.4,
        gm_transverse: -0.35,
        capsize_warn: true,
        ..Default::default()
    };
    let w = warning_lines(Craft::Boat, &capsize);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].tone, DashTone::Alert);
    assert!(w[0].text.contains("-0.35"));

    let flood_only = DashTelemetry {
        flood_pct: 0.30,
        gm_transverse: 1.1,
        capsize_warn: false,
        ..Default::default()
    };
    let w2 = warning_lines(Craft::Boat, &flood_only);
    assert_eq!(w2.len(), 1);
    assert_eq!(w2[0].tone, DashTone::Caution);
    assert!(w2[0].text.contains("30"));

    let line = telemetry_line(Craft::Boat, &capsize);
    assert_eq!(line.tone, DashTone::Telemetry);
    assert!(line.text.contains("2.10") && line.text.contains("0.90") && line.text.contains("210"));
}

#[test]
fn car_switches_between_dry_and_wet_telemetry_and_debug_ratios() {
    let dry = DashTelemetry {
        mass: 166.7,
        total_drag: 25.0,
        displacement: 0.0,
        ..Default::default()
    };
    let dry_line = telemetry_line(Craft::Car, &dry);
    let wet = DashTelemetry {
        displacement: 12.4,
        ..dry
    };
    let wet_line = telemetry_line(Craft::Car, &wet);
    assert!(dry_line.text.contains("166.7"));
    assert!(wet_line.text.contains("12.4"));
    assert_ne!(dry_line.text, wet_line.text);

    let dbg = debug_vehicle_lines(
        Craft::Plane,
        &DashTelemetry {
            rho_air: 0.026,
            static_margin: 0.95,
            total_lift: 1000.0,
            weight: 500.0,
            total_thrust: 300.0,
            total_drag: 100.0,
            gm_transverse: 2.1,
            gm_longitudinal: 4.5,
            stall_warn: true,
            ..Default::default()
        },
    );
    assert_eq!(dbg.len(), 3);
    assert!(dbg[0].contains("0.0260") && dbg[0].contains("2.00") && dbg[0].contains("3.00"));
    assert!(dbg[1].contains("2.10") && dbg[1].contains("4.50"));
}

#[test]
fn vehicle_hud_model_degrades_gracefully_without_telemetry() {
    let bare = Dash {
        craft: Craft::Plane,
        speed: 18.0,
        height: Some(9.0),
        hint: None,
        gauge: Gauge::default(),
        telemetry: None,
        attitude: None,
    };
    let model = super::vehicles::dash_model::build_vehicle_hud(
        &bare,
        Vec::new(),
        false,
        mw_ui::InputPromptMode::KeyboardMouse,
        false,
        true,
        0.0,
    );
    assert_eq!(model.mode, mw_ui::vehicle_hud::VehicleMode::Plane);
    assert!(model.tel.ias.is_none());
    assert!(model.tel.pitch_deg.is_none());
    assert!(!model.show_key_prompts);
    assert!(model.reduced_motion);
}
