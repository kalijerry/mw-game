//! 斜杠命令参数提示（`mw_chat::usage`）与中英文说明键一致性测试。

use mw_chat::i18n::{default_localizer, with_override, Locale};
use mw_chat::usage::{all_desc_keys, arg_hint, simple_params, TOO_MANY_KEY};
use mw_chat::{ArgHint, SPECS};

fn localizer_for(name: &str) -> mw_chat::i18n::Localizer {
    let mut loc = default_localizer();
    loc.set_locale(Locale::parse(name).unwrap());
    loc
}

fn slice_chars(s: &str, range: std::ops::Range<usize>) -> String {
    s.chars().skip(range.start).take(range.len()).collect()
}

fn assert_highlight(hint: &ArgHint, expected_token: &str) {
    let range = hint
        .highlight
        .clone()
        .unwrap_or_else(|| panic!("expected highlight {expected_token:?} in {hint:?}"));
    assert_eq!(slice_chars(hint.usage, range), expected_token);
    assert!(!hint.too_many);
}

#[test]
fn all_specs_and_arg_keys_match_zh_and_en() {
    let keys = all_desc_keys();
    assert!(!keys.is_empty());
    for lang in ["zh_cn", "en_us"] {
        with_override(localizer_for(lang), || {
            for key in &keys {
                let text = mw_chat::i18n::tr(key);
                assert!(
                    !text.is_empty() && text != *key,
                    "missing or bare translation in {lang} for {key}: {text:?}"
                );
            }
        });
    }
    for spec in SPECS {
        let line = format!("/{} ", spec.name);
        let hint = arg_hint(&line, line.chars().count(), true)
            .unwrap_or_else(|| panic!("command {} returned None for {line:?}", spec.name));
        assert!(
            !hint.desc_key.is_empty(),
            "empty desc_key for {}",
            spec.name
        );
        if let Some(params) = simple_params(spec.name) {
            for param in params {
                assert!(
                    spec.usage.contains(param.token),
                    "{}: token {:?} missing from {:?}",
                    spec.name,
                    param.token,
                    spec.usage
                );
                assert!(
                    param
                        .desc_key
                        .starts_with(&format!("chat.arg.{}.", spec.name)),
                    "unexpected desc_key {:?} for {}",
                    param.desc_key,
                    spec.name
                );
            }
        }
    }
}

#[test]
fn plain_chat_and_incomplete_commands_return_none() {
    assert_eq!(arg_hint("hello world", 11, true), None);
    assert_eq!(arg_hint("", 0, true), None);
    assert_eq!(arg_hint("/", 1, true), None);
    assert_eq!(arg_hint("/give", 5, true), None);
    assert_eq!(arg_hint("/ give stone", 10, true), None);
    assert_eq!(arg_hint("/unknown arg", 12, true), None);
    assert_eq!(arg_hint("//set stone", 11, true), None);
    // 光标仍在命令名内部时不显示参数提示。
    assert_eq!(arg_hint("/give stone", 3, true), None);
    assert_eq!(arg_hint("/give stone", 5, true), None);
}

#[test]
fn privilege_filter_hides_cheats_when_disallowed() {
    for cmd in ["/give ", "/tp ", "/gamemode ", "/forceload ", "/setblock "] {
        assert_eq!(arg_hint(cmd, cmd.len(), false), None, "{cmd}");
        assert!(arg_hint(cmd, cmd.len(), true).is_some(), "{cmd}");
    }
    for cmd in ["/help ", "/cheats ", "/waypoint ", "/me ", "/spawn "] {
        assert!(arg_hint(cmd, cmd.len(), false).is_some(), "{cmd}");
    }
}

#[test]
fn aliases_and_cursor_positions_track_current_arg() {
    let h = arg_hint("/gm ", 4, true).unwrap();
    assert_highlight(&h, "<survival|creative>");
    assert_eq!(h.desc_key, "chat.arg.gamemode.mode");

    let h = arg_hint("/wp add Base Camp", 10, true).unwrap();
    assert_highlight(&h, "<name>");
    assert_eq!(h.arg_name, "name");

    // 在行中间编辑参数。
    let line = "/setblock 10 64 -5 stone";
    assert_highlight(&arg_hint(line, 11, true).unwrap(), "<x>");
    assert_highlight(&arg_hint(line, 14, true).unwrap(), "<y>");
    assert_highlight(&arg_hint(line, 17, true).unwrap(), "<z>");
    assert_highlight(&arg_hint(line, 21, true).unwrap(), "<block>");

    // 可选 @s 选择器。
    assert_highlight(&arg_hint("/give ", 6, true).unwrap(), "<item>");
    assert_highlight(&arg_hint("/give stone ", 12, true).unwrap(), "[count]");
    assert_highlight(&arg_hint("/give @s ", 9, true).unwrap(), "<item>");
    assert_highlight(&arg_hint("/give @s stone ", 15, true).unwrap(), "[count]");
    assert_highlight(&arg_hint("/give @s stone", 7, true).unwrap(), "[player]");

    // 多字节中文输入不发生字符/字节错位。
    let cjk = "/me 你好 世界";
    let h = arg_hint(cjk, cjk.chars().count(), true).unwrap();
    assert_highlight(&h, "<action>");
}

#[test]
fn multi_branch_commands_resolve_or_stay_unhighlighted() {
    // /tp
    let h = arg_hint("/tp ", 4, true).unwrap();
    assert_eq!(h.highlight, None);
    assert!(!h.too_many);
    assert_eq!(h.desc_key, "chat.cmd.tp.help");

    let h = arg_hint("/tp @s ", 7, true).unwrap();
    assert_eq!(h.highlight, None);
    assert!(!h.too_many);

    let h = arg_hint("/tp s", 5, true).unwrap();
    assert_eq!(h.highlight, None);

    assert_highlight(&arg_hint("/tp ~ ~10 ~", 4, true).unwrap(), "<x>");
    assert_highlight(&arg_hint("/tp ~ ~10 ~", 8, true).unwrap(), "<y>");
    assert_highlight(&arg_hint("/tp ~ ~10 ~", 11, true).unwrap(), "<z>");
    assert_highlight(&arg_hint("/tp @s 1 2 3", 10, true).unwrap(), "<y>");
    assert_highlight(&arg_hint("/tp spawn", 9, true).unwrap(), "spawn");
    assert_highlight(&arg_hint("/tp home", 8, true).unwrap(), "home");
    assert_highlight(
        &arg_hint("/tp north tower", 14, true).unwrap(),
        "<waypoint>",
    );

    // /time
    assert_eq!(arg_hint("/time ", 6, true).unwrap().highlight, None);
    assert_highlight(&arg_hint("/time set ", 10, true).unwrap(), "<time>");
    assert_highlight(&arg_hint("/time add ", 10, true).unwrap(), "<hours>");
    assert_highlight(&arg_hint("/time query", 11, true).unwrap(), "query");

    // /waypoint
    assert_eq!(arg_hint("/waypoint ", 10, true).unwrap().highlight, None);
    assert_highlight(&arg_hint("/wp rm old camp", 10, true).unwrap(), "<name>");

    // /forceload
    assert_eq!(arg_hint("/forceload ", 11, true).unwrap().highlight, None);
    assert_eq!(
        arg_hint("/forceload add ", 15, true).unwrap().highlight,
        None
    );
    assert_highlight(
        &arg_hint("/forceload add 1 2 3 4", 22, true).unwrap(),
        "[rh]",
    );
    assert_highlight(
        &arg_hint("/forceload remove ", 18, true).unwrap(),
        "[all|id|cx cy cz]",
    );
    assert_highlight(&arg_hint("/forceload remove all", 20, true).unwrap(), "all");
    assert_highlight(
        &arg_hint("/forceload remove 12 ", 21, true).unwrap(),
        "<cy>",
    );
    assert_highlight(
        &arg_hint("/forceload remove 1 2 3", 23, true).unwrap(),
        "<cz>",
    );
    assert_highlight(&arg_hint("/forceload query ", 17, true).unwrap(), "[cx]");
}

#[test]
fn zero_arg_and_overflow_mark_too_many() {
    for line in [
        "/spawn ",
        "/pos extra",
        "/give stone 4 extra",
        "/give @s stone 4 extra",
        "/tp 1 2 3 4",
        "/tp spawn extra",
        "/time query extra",
        "/time set noon extra",
        "/waypoint list extra",
        "/forceload list extra",
        "/forceload remove all extra",
        "/forceload add 1 2 3 4 5 6",
        "/fly on extra",
    ] {
        let h = arg_hint(line, line.chars().count(), true).unwrap();
        assert!(h.too_many, "expected too_many for {line:?}, got {h:?}");
        assert_eq!(h.highlight, None);
        assert_eq!(h.desc_key, TOO_MANY_KEY);
    }
}
