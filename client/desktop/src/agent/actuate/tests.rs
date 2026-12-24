//! `actuate` 模块单元测试：限速视角增量、有界输入、禁用/遮挡拒绝与思考暂停门禁。

use super::*;
use crate::agent::ui_scan::UiElement;

fn elem(id: &str, rect: [f32; 4], enabled: bool) -> UiElement {
    UiElement {
        id: id.to_string(),
        label: id.to_string(),
        rect,
        enabled,
        role: None,
        source: None,
        focused: false,
        hovered: false,
        checked: None,
        value: None,
        tooltip: None,
        scroll: None,
        actions: Vec::new(),
    }
}

#[test]
fn look_delta_enforces_human_turn_rate_cap() {
    let (d, speed, ms, clamped) = parse_look_delta(&json!({
        "dyaw_deg": 360.0,
        "max_speed_deg_per_sec": 9999.0,
        "duration_ms": 0
    }))
    .unwrap();
    assert_eq!(d.dyaw_deg, MAX_LOOK_DELTA_DEG);
    assert_eq!(speed, MAX_LOOK_SPEED_DEG_PER_SEC);
    assert!(ms >= 500 && clamped);
}

#[test]
fn hold_and_drag_enforce_bounds() {
    assert!(parse_hold(&json!({"action": "forward", "ticks": 4})).is_ok());
    assert!(parse_hold(&json!({"action": "forward", "ticks": 9999})).is_err());
    assert!(parse_hold(&json!({"action": "teleport", "duration_ms": 100})).is_err());
    let ui = vec![
        elem("a", [0.0, 0.0, 20.0, 20.0], true),
        elem("b", [100.0, 100.0, 20.0, 20.0], true),
    ];
    assert!(resolve_drag(
        &ui,
        &json!({"from_id": "a", "to_id": "b", "duration_ms": 200})
    )
    .is_ok());
    assert!(resolve_drag(
        &ui,
        &json!({"from_id": "a", "to_id": "b", "duration_ms": 99999})
    )
    .is_err());
}

#[test]
fn widget_act_rejects_disabled_and_occluded() {
    let ui = vec![
        elem("disabled_btn", [0.0, 0.0, 100.0, 40.0], false),
        elem("covered_btn", [0.0, 50.0, 100.0, 40.0], true),
        elem("modal", [0.0, 40.0, 120.0, 80.0], true),
    ];
    assert!(
        resolve_widget_action(&ui, &json!({"target_id": "disabled_btn", "kind": "click"})).is_err()
    );
    assert!(
        resolve_widget_action(&ui, &json!({"target_id": "covered_btn", "kind": "click"})).is_err()
    );
    let (_, pos) =
        resolve_widget_action(&ui, &json!({"target_id": "modal", "kind": "click"})).unwrap();
    assert_eq!(pos, [60.0, 80.0]);
}

#[test]
fn think_pause_rejects_remote_and_perf() {
    assert!(check_think_pause_target("play", true, true).is_ok());
    assert!(check_think_pause_target("play", false, true).is_err());
    assert!(check_think_pause_target("play", false, false).is_err());
    assert!(check_think_pause_target("perf", true, false).is_err());
    assert!(check_think_pause_target("loading", true, true).is_err());
}

#[test]
fn think_pause_reply_includes_frozen_clock_snapshot() {
    let reply = think_pause_reply(true, true, 123, 0.382375, "09:10", "day");
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["paused"], true);
    assert_eq!(reply["think_paused"], true);
    assert_eq!(reply["sim_tick"], 123);
    assert_eq!(reply["clock_text"], "09:10");
    assert_eq!(reply["day_phase"], "day");
    assert!((reply["day_fraction"].as_f64().unwrap() - 0.382375).abs() < 1e-6);
}

#[test]
fn runner_smoothly_steps_look_delta_and_hold() {
    let mut runner = ActuateRunner::default();
    let (tx, rx) = mpsc::channel();
    let t0 = Instant::now();
    runner.start(
        ActiveActuate::LookDelta {
            dyaw_deg: 90.0,
            dpitch_deg: 0.0,
            applied_yaw_deg: 0.0,
            applied_pitch_deg: 0.0,
            clamped: false,
            elapsed: Duration::ZERO,
            duration: Duration::from_millis(500),
            reply: tx,
        },
        t0,
    );
    match runner.tick(t0 + Duration::from_millis(250)) {
        ActuateStep::ApplyLook { dyaw_rad, done, .. } => {
            assert!((dyaw_rad.to_degrees() - 45.0).abs() < 1e-3);
            assert!(done.is_none());
        }
        _ => panic!("expected ApplyLook"),
    }
    match runner.tick(t0 + Duration::from_millis(500)) {
        ActuateStep::ApplyLook { dyaw_rad, done, .. } => {
            assert!((dyaw_rad.to_degrees() - 45.0).abs() < 1e-3);
            let (reply, resp) = done.expect("finished");
            let _ = reply.send(resp);
        }
        _ => panic!("expected ApplyLook final"),
    }
    assert_eq!(rx.recv().unwrap()["ok"], true);
}
