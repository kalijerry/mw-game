//! `profile` 模块单元测试：启动参数优先级、门禁拦截与事件脱敏。

use super::*;

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn launch_mode_defaults_and_precedence() {
    assert!(!resolve_launch_mode(&os(&[]), false).enabled);
    let agent = resolve_launch_mode(&os(&["--agent"]), false);
    assert!(agent.enabled && agent.profile == AgentProfile::Dev);
    let playtest = resolve_launch_mode(&os(&["--playtest"]), false);
    assert!(playtest.enabled && playtest.profile == AgentProfile::Authentic);
    let both = resolve_launch_mode(&os(&["--agent", "--playtest"]), false);
    assert!(both.enabled && both.profile == AgentProfile::Authentic);
    let dev = resolve_launch_mode(&os(&["--playtest", "--playtest-profile=dev"]), false);
    assert!(dev.enabled && dev.profile == AgentProfile::Dev);
    let bad = resolve_launch_mode(&os(&["--playtest-profile=godmode"]), false);
    assert!(bad.enabled && bad.profile == AgentProfile::Authentic);
    assert_eq!(bad.invalid_profile.as_deref(), Some("godmode"));
}

#[test]
fn authentic_policy_rejects_forbidden_tools_and_look_at() {
    for cmd in AUTHENTIC_FORBIDDEN {
        assert!(!is_tool_visible(AgentProfile::Authentic, cmd));
        assert!(is_tool_visible(AgentProfile::Dev, cmd));
        assert!(check_request(AgentProfile::Authentic, &json!({"cmd": cmd})).is_err());
    }
    assert!(check_request(
        AgentProfile::Authentic,
        &json!({"cmd": "agent.look", "at": [1, 2, 3]})
    )
    .is_err());
    assert!(check_request(AgentProfile::Authentic, &json!({"cmd": "agent.look_delta"})).is_ok());
    assert!(check_request(AgentProfile::Authentic, &json!({"cmd": "agent.ego_state"})).is_ok());
}

#[test]
fn authentic_event_sanitization_strips_cheats_ids_and_hidden_coords() {
    let events = vec![
        json!({"seq": 1, "t_ms": 10, "kind": "action", "text": "op=0 ok (8 bytes)"}),
        json!({"seq": 2, "t_ms": 20, "kind": "chat", "text": "/give player base:stone 64"}),
        json!({"seq": 3, "t_ms": 30, "kind": "fx", "text": "block_break base:stone @[12, 64, -3]"}),
        json!({"seq": 4, "t_ms": 40, "kind": "notice", "text": "hit entity_id=42 actor_id=7"}),
        json!({"seq": 5, "t_ms": 50, "kind": "notice", "text": "valid=true grid=4 id=9"}),
    ];
    let hidden = sanitize_events(events.clone(), AgentProfile::Authentic, false);
    assert_eq!(hidden.len(), 3);
    assert_eq!(hidden[0]["text"], "block_break base:stone");
    assert_eq!(hidden[1]["text"], "hit");
    assert_eq!(hidden[2]["text"], "valid=true grid=4");
    let shown = sanitize_events(events, AgentProfile::Authentic, true);
    assert_eq!(shown[0]["text"], "block_break base:stone @[12, 64, -3]");
}
