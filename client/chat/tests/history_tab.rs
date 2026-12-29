//! 终端式历史记录回归与 Tab / Shift+Tab（LCP、反向循环、光标处补全）测试。

use mw_chat::names::Named;
use mw_chat::{Chat, ChatKey, Names, Submitted};

fn chat_with_items(items: &[(&str, &str)]) -> Chat {
    let mut chat = Chat::default();
    chat.names = Names {
        players: Vec::new(),
        items: items
            .iter()
            .map(|(id, label)| Named::new(id, *label))
            .collect(),
        blocks: vec![Named::new("base:stone_brick", "石砖")],
    };
    chat
}

#[test]
fn history_restores_draft_and_keeps_cursor_at_end() {
    let mut chat = Chat::default();
    chat.open("/pos");
    assert!(matches!(
        chat.key(ChatKey::Enter),
        Some(Submitted::Command(_))
    ));
    chat.open("first");
    assert_eq!(
        chat.key(ChatKey::Enter),
        Some(Submitted::Say("first".into()))
    );

    chat.open("draft text");
    chat.key(ChatKey::Left);
    chat.key(ChatKey::Left);
    assert_eq!(chat.line.cursor(), 8);

    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "first");
    assert_eq!(chat.line.cursor(), 5);

    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "/pos");
    assert_eq!(chat.line.cursor(), 4);

    // 越过最早条目时保持在第一条，光标仍在行尾。
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "/pos");
    assert_eq!(chat.line.cursor(), 4);

    chat.key(ChatKey::Down);
    assert_eq!(chat.line.text(), "first");
    assert_eq!(chat.line.cursor(), 5);

    chat.key(ChatKey::Down);
    assert_eq!(chat.line.text(), "draft text");
    assert_eq!(chat.line.cursor(), 10);
}

#[test]
fn editing_history_entry_does_not_mutate_stored_history() {
    let mut chat = Chat::default();
    chat.open("alpha");
    chat.key(ChatKey::Enter);
    chat.open("beta");
    chat.key(ChatKey::Enter);

    chat.open("tmp");
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "beta");
    chat.text(" edited");
    assert_eq!(chat.line.text(), "beta edited");

    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "alpha");
    chat.key(ChatKey::Down);
    assert_eq!(chat.line.text(), "beta");
    chat.key(ChatKey::Down);
    assert_eq!(chat.line.text(), "tmp");
}

#[test]
fn history_skips_empty_whitespace_and_adjacent_duplicates() {
    let mut chat = Chat::default();
    chat.open("");
    assert_eq!(chat.key(ChatKey::Enter), None);
    chat.open("   \t  ");
    assert_eq!(chat.key(ChatKey::Enter), None);

    chat.open("one");
    chat.key(ChatKey::Enter);
    // 与上一条完全相同的行不重复记入。
    chat.open("one");
    assert_eq!(chat.line.take(), "one");
    chat.open("two");
    chat.key(ChatKey::Enter);
    // 非相邻重复会正常记入。
    chat.open("one");
    chat.key(ChatKey::Enter);

    chat.open("");
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "one");
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "two");
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "one");
    chat.key(ChatKey::Up);
    assert_eq!(chat.line.text(), "one");
}

#[test]
fn history_caps_at_50_and_persists_across_reopen() {
    let mut chat = Chat::default();
    for i in 0..55 {
        chat.open(&format!("msg-{i}"));
        assert_eq!(
            chat.key(ChatKey::Enter),
            Some(Submitted::Say(format!("msg-{i}")))
        );
    }
    // 关闭再打开聊天框后，同一进程内历史仍在。
    chat.open("x");
    chat.close();
    chat.open("");

    let mut seen = Vec::new();
    for _ in 0..60 {
        chat.key(ChatKey::Up);
        let t = chat.line.text();
        if seen.last() == Some(&t) {
            break;
        }
        seen.push(t);
    }
    assert_eq!(seen.len(), 50);
    assert_eq!(seen.first().map(String::as_str), Some("msg-54"));
    assert_eq!(seen.last().map(String::as_str), Some("msg-5"));
}

#[test]
fn tab_extends_lcp_then_cycles_forward_and_back() {
    let mut chat = chat_with_items(&[("stone_axe", "石斧"), ("stone_pickaxe", "石镐")]);
    chat.open("/give stone");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone_");
    assert_eq!(chat.line.cursor(), "/give base:stone_".chars().count());
    assert_eq!(chat.hints().1, None);

    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone_axe");
    assert_eq!(chat.hints().1, Some(0));

    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone_pickaxe");
    assert_eq!(chat.hints().1, Some(1));

    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "/give base:stone_axe");
    assert_eq!(chat.hints().1, Some(0));

    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "/give base:stone_pickaxe");
    assert_eq!(chat.hints().1, Some(1));
}

#[test]
fn backtab_from_lcp_or_initial_starts_at_last_candidate() {
    let mut chat = chat_with_items(&[("stone_axe", "石斧"), ("stone_pickaxe", "石镐")]);
    chat.open("/give stone");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone_");
    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "/give base:stone_pickaxe");

    let mut c2 = Chat::default();
    c2.open("/t");
    for want in ["/tp", "/tntspeed", "/time", "/teammsg", "/tp"] {
        c2.key(ChatKey::BackTab);
        assert_eq!(c2.line.text(), want);
    }
}

#[test]
fn lcp_matching_a_candidate_selects_it_without_duplicate_tab_step() {
    let mut chat = Chat::default();
    chat.open("/spaw");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/spawn");
    assert_eq!(chat.hints().1, Some(0));
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/spawnpoint");
    assert_eq!(chat.hints().1, Some(1));
    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "/spawn");
    assert_eq!(chat.hints().1, Some(0));
}

#[test]
fn completion_preserves_text_after_cursor_and_handles_utf8() {
    let mut chat = chat_with_items(&[("stone", "石头")]);
    chat.open("/give st 1");
    // 光标放在 "st" 后、" 1" 前（字符下标 8）。
    chat.key(ChatKey::Left);
    chat.key(ChatKey::Left);
    assert_eq!(chat.line.cursor(), 8);

    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone  1");
    assert_eq!(chat.line.cursor(), "/give base:stone ".chars().count());

    // 中文字符与行中补全不按字节误切。
    let mut cjk = chat_with_items(&[("stone", "石头")]);
    cjk.open("/give 石 数量");
    cjk.line.set_with_cursor("/give 石 数量", 7);
    cjk.key(ChatKey::Tab);
    assert_eq!(cjk.line.text(), "/give base:stone  数量");
    assert_eq!(cjk.line.cursor(), "/give base:stone ".chars().count());
}

#[test]
fn mid_line_multi_candidate_completion_keeps_suffix_across_cycles() {
    let mut chat = Chat::default();
    chat.open("/t 123");
    chat.line.set_with_cursor("/t 123", 2);
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/teammsg 123");
    assert_eq!(chat.line.cursor(), 8);
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/time 123");
    assert_eq!(chat.line.cursor(), 5);
    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "/teammsg 123");
    assert_eq!(chat.line.cursor(), 8);
}

#[test]
fn empty_candidates_leave_line_and_cursor_untouched() {
    let mut chat = chat_with_items(&[("stone", "石头")]);
    chat.open("hello world");
    chat.line.set_with_cursor("hello world", 5);
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "hello world");
    assert_eq!(chat.line.cursor(), 5);
    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "hello world");
    assert_eq!(chat.line.cursor(), 5);

    chat.open("/time ");
    chat.line.set_with_cursor("/time ", 0);
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/time ");
    assert_eq!(chat.line.cursor(), 0);
}

#[test]
fn edit_subcommand_completion_supports_backtab() {
    let mut chat = Chat::default();
    chat.open("//se");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "//sel");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "//set");
    chat.key(ChatKey::BackTab);
    assert_eq!(chat.line.text(), "//sel");

    chat.open("/edit sp");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/edit sphere ");
    assert_eq!(chat.line.cursor(), "/edit sphere ".chars().count());
}
