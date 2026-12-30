//! 聊天/指令草稿保留与私聊/队伍消息命令（`/msg`、`/tell`、`/whisper`、`/teammsg`、`/friends`）测试。

use mw_chat::complete::{hints, Names};
use mw_chat::{parse, Chat, ChatKey, Command, Submitted};

#[test]
fn closing_chat_or_command_preserves_and_restores_drafts() {
    let mut chat = Chat::default();

    // 普通聊天半句按 Esc 关闭，再按 T 恢复；按 Enter 发送后清空。
    chat.open_with_draft("");
    chat.text("半句话测试");
    assert_eq!(chat.key(ChatKey::Escape), None);
    assert!(!chat.is_open());
    assert_eq!(chat.drafts(), ("半句话测试", ""));

    chat.open_with_draft("");
    assert_eq!(chat.line.text(), "半句话测试");
    assert_eq!(chat.line.cursor(), "半句话测试".chars().count());
    assert_eq!(
        chat.key(ChatKey::Enter),
        Some(Submitted::Say("半句话测试".into()))
    );
    assert_eq!(chat.drafts(), ("", ""));

    // 指令输入半段按 Esc 关闭，按 / 或无聊天草稿时按 T 均恢复。
    chat.open_with_draft("/");
    chat.text("msg bob hel");
    chat.key(ChatKey::Escape);
    assert_eq!(chat.drafts(), ("", "/msg bob hel"));
    chat.open_with_draft("/");
    assert_eq!(chat.line.text(), "/msg bob hel");
    chat.key(ChatKey::Escape);
    chat.open_with_draft("");
    assert_eq!(chat.line.text(), "/msg bob hel");

    // 主动删空后再按 Esc 清除对应草稿。
    chat.select_all();
    chat.key(ChatKey::Backspace);
    chat.key(ChatKey::Escape);
    assert_eq!(chat.drafts(), ("", ""));

    // 已有普通聊天草稿时，用 / 执行一次指令并发送不应丢失聊天草稿。
    chat.open_with_draft("");
    chat.text("keep me");
    chat.key(ChatKey::Escape);
    chat.open_with_draft("/");
    assert_eq!(chat.line.text(), "/");
    chat.text("pos");
    assert_eq!(
        chat.key(ChatKey::Enter),
        Some(Submitted::Command(Command::Pos))
    );
    assert_eq!(chat.drafts(), ("keep me", ""));
}

#[test]
fn whisper_and_teammsg_parse_and_complete_without_cheats() {
    for head in ["/msg", "/tell", "/whisper", "/w"] {
        assert_eq!(
            parse(&format!("{head} Alice hello world")),
            Ok(Command::Msg {
                target: "Alice".into(),
                text: "hello world".into(),
            })
        );
        assert!(parse(&format!("{head} Alice")).is_err());
    }
    assert_eq!(
        parse("/teammsg meet at base"),
        Ok(Command::TeamMsg {
            text: "meet at base".into()
        })
    );
    assert_eq!(parse("/tm hi"), Ok(Command::TeamMsg { text: "hi".into() }));
    assert!(parse("/teammsg").is_err());
    assert_eq!(parse("/friends"), Ok(Command::Friends));
    assert_eq!(parse("/invite"), Ok(Command::Friends));

    // 无作弊权限下私聊仍可补全在线玩家名，且不混入 @a。
    let names = Names {
        players: vec!["Alice".into(), "Bob".into()],
        ..Names::default()
    };
    let got: Vec<String> = hints("/msg A", false, &names)
        .into_iter()
        .map(|h| h.line)
        .collect();
    assert_eq!(got, ["/msg Alice"]);
    let all_got: Vec<String> = hints("/whisper ", false, &names)
        .into_iter()
        .map(|h| h.line)
        .collect();
    assert_eq!(all_got, ["/whisper Alice", "/whisper Bob"]);
}
