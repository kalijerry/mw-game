use super::*;
use mw_chat::{ChatLog, Kind};
use serde_json::json;

#[test]
fn captures_success_and_error_reply_lines() {
    let mut log = ChatLog::new(20);
    log.push(Kind::System, "old line", 1.0);
    let snap = log.recent(log.len(), 0);
    let mark = ChatMark::capture(&snap);

    log.push(Kind::System, "gave base:stone x4", 2.0);
    let snap = log.recent(log.len(), 0);
    let lines = mark.collect_since(&snap);
    assert_eq!(lines, vec!["gave base:stone x4"]);
    assert_eq!(
        resolve_command_poll(lines, false),
        PollOutcome::Reply(json!({
            "ok": true,
            "remote": true,
            "lines": ["gave base:stone x4"],
        }))
    );

    let mark2 = ChatMark::capture(&snap);
    log.push(Kind::Error, "没有叫“foo”的物品", 3.0);
    let snap2 = log.recent(log.len(), 0);
    let err_lines = mark2.collect_since(&snap2);
    assert_eq!(err_lines, vec!["没有叫“foo”的物品"]);
    assert_eq!(
        resolve_command_poll(err_lines, false),
        PollOutcome::Reply(json!({
            "ok": true,
            "remote": true,
            "lines": ["没有叫“foo”的物品"],
        }))
    );
}

#[test]
fn collects_new_lines_when_ring_buffer_is_full() {
    let mut log = ChatLog::new(4);
    for i in 0..4 {
        log.push(Kind::System, format!("line-{i}"), i as f64);
    }
    let before = log.recent(log.len(), 0);
    let mark = ChatMark::capture(&before);
    assert!(mark.collect_since(&before).is_empty());

    log.push(Kind::System, "reply-1\nreply-2", 10.0);
    let after = log.recent(log.len(), 0);
    assert_eq!(mark.collect_since(&after), vec!["reply-1", "reply-2"]);

    let mark_same = ChatMark::capture(&after);
    log.push(Kind::System, "reply-2", 11.0);
    let after_same_text = log.recent(log.len(), 0);
    assert_eq!(mark_same.collect_since(&after_same_text), vec!["reply-2"]);
}

#[test]
fn timeout_returns_fallback_unless_reply_arrived() {
    assert_eq!(resolve_command_poll(vec![], false), PollOutcome::Pending);
    assert_eq!(
        resolve_command_poll(vec![], true),
        PollOutcome::Timeout(json!({
            "ok": false,
            "remote": true,
            "lines": [],
            "timed_out": true,
            "error": "等待服务端指令回执超时",
        }))
    );
    assert_eq!(
        resolve_command_poll(vec!["day time set".to_owned()], true),
        PollOutcome::Reply(json!({
            "ok": true,
            "remote": true,
            "lines": ["day time set"],
        }))
    );
}

#[test]
fn distinguishes_silent_local_commands_and_parses_timeout() {
    let clear_chat = Submitted::Command(mw_chat::parse("/clearchat").unwrap());
    let map = Submitted::Command(mw_chat::parse("/map").unwrap());
    let clear_inv = Submitted::Command(mw_chat::parse("/clear").unwrap());
    let give = Submitted::Command(mw_chat::parse("/give stone 1").unwrap());
    let time = Submitted::Command(mw_chat::parse("/time set day").unwrap());
    assert!(is_silent_local_remote_cmd(&clear_chat));
    assert!(is_silent_local_remote_cmd(&map));
    assert!(!is_silent_local_remote_cmd(&clear_inv));
    assert!(!is_silent_local_remote_cmd(&give));
    assert!(!is_silent_local_remote_cmd(&time));

    assert_eq!(
        parse_command_timeout(&json!({"text": "/time set day"})),
        Duration::from_millis(DEFAULT_COMMAND_WAIT_MS)
    );
    assert_eq!(
        parse_command_timeout(&json!({"text": "/time set day", "timeout_ms": 1500})),
        Duration::from_millis(1300)
    );
    assert_eq!(
        parse_command_timeout(&json!({"text": "/time set day", "timeout_ms": 500})),
        Duration::from_millis(300)
    );
}
