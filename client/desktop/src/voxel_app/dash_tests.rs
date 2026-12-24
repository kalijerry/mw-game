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

#[test]
fn all_seven_vehicles_map_to_their_expected_ride_scene() {
    use super::vehicles::scene_keys::{ride_for_actor_kind, ride_for_craft};
    use mw_keymap::Ride;

    assert_eq!(ride_for_craft(Craft::Car), Ride::Ground);
    assert_eq!(ride_for_actor_kind("base:cart"), Ride::Ground);
    assert_eq!(ride_for_actor_kind("base:mount"), Ride::Ground);
    assert_eq!(ride_for_actor_kind("base:boat"), Ride::Water);
    assert_eq!(ride_for_craft(Craft::Boat), Ride::Water);
    assert_eq!(ride_for_craft(Craft::Lifter), Ride::Air);
    assert_eq!(ride_for_craft(Craft::Plane), Ride::Air);
}

#[test]
fn air_down_rebind_updates_dash_prompts_without_affecting_walk_sprint() {
    use super::vehicles::scene_keys::{craft_key_prompts, craft_role_label, dash_key_line};
    use mw_ui::keybinds::gamepad::PadBinds;
    use mw_ui::keybinds::pad_adapter::InputPromptMode;
    use mw_ui::{Action, KeyBinds, VehicleAction, VehicleRole};

    let mut keys = KeyBinds::default();
    let pad = PadBinds::default();
    keys.keymap_mut().bind(&VehicleAction::AirDown.id(), "KeyZ");

    // 步行疾跑不受空中场景改键影响。
    assert_eq!(keys.key(Action::Sprint), "ControlLeft");
    assert_eq!(keys.vehicle_key(VehicleAction::AirDown), "KeyZ");

    let mode = InputPromptMode::KeyboardMouse;
    let lifter_line = dash_key_line(Craft::Lifter, mode, &keys, &pad);
    let plane_line = dash_key_line(Craft::Plane, mode, &keys, &pad);
    let car_line = dash_key_line(Craft::Car, mode, &keys, &pad);
    let boat_line = dash_key_line(Craft::Boat, mode, &keys, &pad);

    assert!(lifter_line.contains("Z 下降"), "{lifter_line}");
    assert!(plane_line.contains("Z 压头"), "{plane_line}");
    assert!(
        car_line.contains("刹车") && !car_line.contains("Z 下降"),
        "{car_line}"
    );
    assert!(
        boat_line.contains("刹车") && !boat_line.contains("Z 压头"),
        "{boat_line}"
    );

    let plane_prompts = craft_key_prompts(Craft::Plane, mode, &keys, &pad);
    assert!(plane_prompts
        .iter()
        .any(|p| p.key == "Z" && p.label == "压头"));

    // 空中下机键独立改键，也不影响地面与水上仪表。
    keys.keymap_mut()
        .bind(&VehicleAction::AirLeave.id(), "KeyX");
    assert_eq!(
        craft_role_label(Craft::Plane, VehicleRole::Leave, mode, &keys, &pad),
        "X"
    );
    assert_eq!(
        craft_role_label(Craft::Car, VehicleRole::Leave, mode, &keys, &pad),
        "左Shift"
    );
    assert_eq!(
        craft_role_label(Craft::Boat, VehicleRole::Leave, mode, &keys, &pad),
        "左Shift"
    );
    assert_eq!(keys.key(Action::Sneak), "ShiftLeft");
}

#[test]
fn vehicle_shared_key_clash_is_reported_in_default_keymap() {
    use mw_ui::{Action, KeyBinds, VehicleAction};

    let mut keys = KeyBinds::default();
    assert!(keys
        .keymap()
        .conflicts(&VehicleAction::GroundBrake.id())
        .is_empty());
    keys.keymap_mut()
        .bind(&VehicleAction::GroundBrake.id(), "F5");
    let clash = keys.keymap().conflicts(&VehicleAction::GroundBrake.id());
    assert!(clash.iter().any(|a| a.id == Action::CameraView.id()));
    assert!(!keys.keymap().yields(&Action::CameraView.id()));
}
