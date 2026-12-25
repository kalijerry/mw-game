//! 四模驾驶舱平视 HUD 无头单测：降级兼容、对接灯、触屏隐藏键帽、减弱动态效果与主题切换。
use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::measure::FallbackMeasure;
use std::collections::BTreeSet;

fn screen() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 720.0)
}

#[test]
fn all_four_modes_render_cleanly_in_dark_and_light() {
    let measure = FallbackMeasure;
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        for mode in [
            VehicleMode::Car,
            VehicleMode::Boat,
            VehicleMode::Lifter,
            VehicleMode::Plane,
        ] {
            let model = VehicleHudModel {
                mode,
                speed: 24.0,
                height: Some(12.0),
                power_pct: Some(80),
                takeoff: (mode == VehicleMode::Plane).then_some(VehicleTakeoffHint {
                    pull_up: false,
                    need_speed: 28.0,
                }),
                dock: DockLights {
                    loads: true,
                    power: true,
                    ..Default::default()
                },
                tel: VehicleTelemetryInput {
                    ias: Some(24.0),
                    tas: Some(27.0),
                    aoa_deg: Some(12.0),
                    altitude: Some(140.0),
                    draft: Some(1.6),
                    freeboard: Some(0.9),
                    flood_pct: Some(0.32),
                    gm_transverse: Some(-0.2),
                    heat: Some(0.72),
                    buoyant: Some(1.18),
                    mass: Some(150.0),
                    pitch_deg: Some(6.0),
                    roll_deg: Some(-8.0),
                    heading_deg: Some(135.0),
                    climb_rate: Some(2.4),
                    stall_warn: mode == VehicleMode::Plane,
                    capsize_warn: mode == VehicleMode::Boat,
                    hull_damaged: true,
                    ..Default::default()
                },
                key_prompts: vec![VehicleKeyPrompt {
                    key: "W/S".into(),
                    label: "Go".into(),
                }],
                show_key_prompts: true,
                centers_on: true,
                ..Default::default()
            };
            let mut out = DrawList::default();
            out.set_look(look);
            let rects = draw_vehicle_hud(&mut out, screen(), 660.0, &model, &measure);
            assert!(!rects.is_empty(), "{look:?} {mode:?}");
            assert!(!out.cmds.is_empty(), "{look:?} {mode:?}");
            for r in rects {
                assert!(r.x >= 0.0 && r.right() <= 1280.0 + 1.0, "{r:?}");
                assert!(r.y >= 0.0 && r.bottom() <= 660.0 + 1.0, "{r:?}");
            }
        }
    }
}

#[test]
fn graceful_degradation_hides_missing_telemetry_dock_and_touch_keys() {
    let measure = FallbackMeasure;
    let minimal = VehicleHudModel {
        mode: VehicleMode::Plane,
        speed: 10.0,
        height: None,
        power_pct: None,
        takeoff: None,
        dock: DockLights::default(),
        tel: VehicleTelemetryInput::default(),
        key_prompts: vec![VehicleKeyPrompt {
            key: "W".into(),
            label: "Fwd".into(),
        }],
        show_key_prompts: false,
        ..Default::default()
    };
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    let rects = draw_vehicle_hud(&mut out, screen(), 660.0, &minimal, &measure);
    // 仅保留核心速度条 + 5 中心切换芯片，不出现缺失遥测、对接灯或触屏键位提示。
    assert_eq!(rects.len(), 2);
    let texts: Vec<&str> = out
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!texts.iter().any(|t: &&str| t.contains("IAS")));
    assert!(!texts.iter().any(|t: &&str| t.contains("Fwd")));
}

#[test]
fn reduced_motion_produces_constant_alpha_on_alert_pulse() {
    let a = VehicleHudModel {
        reduced_motion: true,
        phase_sec: 0.1,
        ..Default::default()
    };
    let b = VehicleHudModel {
        reduced_motion: true,
        phase_sec: 0.7,
        ..Default::default()
    };
    assert_eq!(pulse_alpha(&a, 240, 120), 240);
    assert_eq!(pulse_alpha(&a, 240, 120), pulse_alpha(&b, 240, 120));
}

#[test]
fn center_legend_uses_five_distinct_colors() {
    let colors: BTreeSet<u32> = CENTER_LEGEND.iter().map(|(_, hex)| *hex).collect();
    assert_eq!(colors.len(), 5);
}
