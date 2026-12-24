//! 玩家侧 MCP 工具约定单元测试：`widget_act` 别名、`hold` 组合动作与 `screen` 兼容值。

use super::hold::SUPPORTED_HOLD_ACTIONS;
use super::*;
use crate::agent::ui_scan::UiElement;

fn elem(id: &str, rect: [f32; 4], enabled: bool) -> UiElement {
    UiElement {
        id: id.to_string(),
        label: id.to_string(),
        rect,
        enabled,
        role: Some("button".to_string()),
        source: Some("mw_ui".to_string()),
        focused: false,
        hovered: false,
        checked: None,
        value: None,
        tooltip: None,
        scroll: None,
        actions: vec!["click".to_string()],
    }
}

#[test]
fn widget_act_accepts_id_alias_and_rejects_mismatch() {
    let ui = vec![elem("btn_play", [10.0, 20.0, 100.0, 40.0], true)];

    let (a1, p1) =
        resolve_widget_action(&ui, &json!({"target_id": "btn_play", "kind": "click"})).unwrap();
    let (a2, p2) = resolve_widget_action(&ui, &json!({"id": "btn_play", "kind": "click"})).unwrap();
    assert_eq!(a1.target_id, "btn_play");
    assert_eq!(a2.target_id, "btn_play");
    assert_eq!(p1, p2);

    // 同值同时传入允许通过；值不一致必须拒绝。
    assert!(resolve_widget_action(
        &ui,
        &json!({"target_id": "btn_play", "id": "btn_play", "kind": "click"})
    )
    .is_ok());
    let mismatch = resolve_widget_action(
        &ui,
        &json!({"target_id": "btn_play", "id": "btn_other", "kind": "click"}),
    )
    .unwrap_err();
    assert!(mismatch.contains("不一致"));

    let missing_id = resolve_widget_action(&ui, &json!({"kind": "click"})).unwrap_err();
    assert!(missing_id.contains("target_id") && missing_id.contains("id"));

    let missing_kind = resolve_widget_action(&ui, &json!({"id": "btn_play"})).unwrap_err();
    assert!(missing_kind.contains("click") && missing_kind.contains("set_text"));
}

#[test]
fn hold_plan_supports_combo_actions_and_preserves_single_compat() {
    for &name in SUPPORTED_HOLD_ACTIONS {
        assert!(parse_hold_plan(&json!({"action": name, "ticks": 1})).is_ok());
    }

    let combo = parse_hold_plan(&json!({
        "actions": ["forward", "jump", "W"],
        "ticks": 6,
        "release": true
    }))
    .unwrap();
    assert_eq!(combo.actions, vec!["forward", "jump"]);
    assert_eq!(combo.binds, vec![UiBind::Forward, UiBind::Jump]);
    assert_eq!(combo.duration_ms, 300);
    assert!(combo.release);

    // 互斥与边界校验。
    assert!(parse_hold_plan(&json!({
        "action": "forward",
        "actions": ["jump"],
        "ticks": 2
    }))
    .is_err());
    assert!(parse_hold_plan(&json!({"actions": [], "ticks": 2})).is_err());
    assert!(parse_hold_plan(&json!({
        "actions": ["w", "s", "a", "d", "jump", "sneak", "sprint", "attack", "use"],
        "ticks": 2
    }))
    .is_err());
    assert!(parse_hold(&json!({"actions": ["forward", "jump"], "ticks": 2})).is_err());
    assert!(parse_hold(&json!({"action": "forward", "ticks": 2})).is_ok());
}

#[test]
fn runner_steps_combo_hold_down_and_release() {
    let mut runner = ActuateRunner::default();
    let (tx, rx) = mpsc::channel();
    let t0 = Instant::now();
    runner.start(
        ActiveActuate::Hold {
            binds: vec![UiBind::Forward, UiBind::Jump],
            actions: vec!["forward".into(), "jump".into()],
            started: false,
            release: true,
            elapsed: Duration::ZERO,
            target: Duration::from_millis(200),
            reply: tx,
        },
        t0,
    );

    match runner.tick(t0) {
        ActuateStep::BindInputs { binds, down, done } => {
            assert_eq!(binds, vec![UiBind::Forward, UiBind::Jump]);
            assert!(down);
            assert!(done.is_none());
        }
        _ => panic!("expected BindInputs down"),
    }

    assert!(matches!(
        runner.tick(t0 + Duration::from_millis(100)),
        ActuateStep::Idle
    ));

    match runner.tick(t0 + Duration::from_millis(200)) {
        ActuateStep::BindInputs { binds, down, done } => {
            assert_eq!(binds, vec![UiBind::Forward, UiBind::Jump]);
            assert!(!down);
            let (reply, resp) = done.expect("finished");
            let _ = reply.send(resp);
        }
        _ => panic!("expected BindInputs up"),
    }

    let resp = rx.recv().unwrap();
    assert_eq!(resp["ok"], true);
    assert_eq!(resp["action"], "forward+jump");
    assert_eq!(resp["actions"], json!(["forward", "jump"]));
    assert_eq!(resp["released"], true);
}

#[test]
fn think_pause_accepts_playing_and_legacy_play() {
    assert!(check_think_pause_target("playing", true, true).is_ok());
    assert!(check_think_pause_target("play", true, true).is_ok());
    assert!(check_think_pause_target("playing", false, true).is_err());
    assert!(check_think_pause_target("title", true, true).is_err());
}
