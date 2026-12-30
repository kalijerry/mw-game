//! 从 `chat` 拆出：`allowed_specs_and_suggest_for_filter_privileged_commands`、`tab_cycles_candidates_and_escape_closes`、`input_editing_handles_cursor_and_wide_chars` 等。

use super::*;

#[test]
fn allowed_specs_and_suggest_for_filter_privileged_commands() {
    let non_priv: Vec<&str> = spec::allowed_specs(false).map(|s| s.name).collect();
    assert_eq!(spec::allowed_specs(true).count(), SPECS.len());
    assert_eq!(non_priv.len(), 17);
    let priv_cmds = "gamemode tp time weather give clear fly speed gravity kill heal spawnpoint";
    for name in priv_cmds.split_ascii_whitespace() {
        assert!(!non_priv.contains(&name), "{name} should be privileged");
    }
    let open_cmds =
        "help pos seed cheats map minimap waypoint dock me msg teammsg friends clearchat diet spawn home sethome";
    for name in open_cmds.split_ascii_whitespace() {
        assert!(non_priv.contains(&name), "{name} should be non-privileged");
    }
    assert!(spec::suggest_for("/g", false).is_empty());
    assert_eq!(
        spec::suggest_for("/g", true),
        vec!["/gamemode", "/gamerule", "/give", "/gravity"]
    );
    assert!(spec::suggest_for("/help g", false).is_empty());
    assert_eq!(
        spec::suggest_for("/help g", true),
        vec![
            "/help gamemode",
            "/help gamerule",
            "/help give",
            "/help gravity"
        ]
    );
    assert_eq!(spec::suggest_for("/tp ", false), vec!["/tp @s"]);
    assert_eq!(spec::suggest_for("/teleport @", true), vec!["/teleport @s"]);
    assert_eq!(spec::suggest_for("/give @", false), vec!["/give @s"]);
}

#[test]
fn tab_cycles_candidates_and_escape_closes() {
    let mut c = Chat::default();
    c.open("/t");
    for want in ["/teammsg", "/time", "/tntspeed", "/tp", "/teammsg"] {
        c.key(ChatKey::Tab);
        assert_eq!(c.line.text(), want);
    }
    c.key(ChatKey::Escape);
    assert!(!c.is_open());
}

#[test]
fn input_editing_handles_cursor_and_wide_chars() {
    let mut l = InputLine::default();
    l.insert("你好ab\n");
    assert_eq!(l.text(), "你好ab");
    l.left();
    l.left();
    l.insert("X");
    assert_eq!(l.text(), "你好Xab");
    l.backspace();
    l.delete();
    assert_eq!(l.text(), "你好b");
    l.home();
    l.backspace();
    assert_eq!(l.text(), "你好b");
    l.end();
    assert_eq!(l.cursor(), 3);
}

#[test]
fn log_caps_fades_and_scrolls() {
    let mut log = ChatLog::new(5);
    for i in 0..8 {
        log.push(Kind::System, format!("m{i}"), i as f64);
    }
    assert_eq!(log.len(), 5);
    assert_eq!(log.recent(2, 0)[1].text, "m7");
    assert_eq!(log.recent(2, 1)[1].text, "m6");
    let fresh = log.fading(8.5, 3.0, 10);
    assert_eq!(fresh.len(), 2);
    log.push(Kind::System, "a\nb", 9.0);
    assert_eq!(log.recent(2, 0)[0].text, "a");
}

#[test]
fn ring_takes_nothing_go_or_clear() {
    use mw_chat::RingOp;
    let ring = |line: &str| mw_chat::parse(line);
    assert_eq!(ring("/ring"), Ok(mw_chat::Command::Ring(RingOp::Build)));
    assert_eq!(ring("/ring GO"), Ok(mw_chat::Command::Ring(RingOp::Go)));
    assert_eq!(
        ring("/ring clear"),
        Ok(mw_chat::Command::Ring(RingOp::Clear))
    );
    assert!(ring("/ring spin").is_err());
}
