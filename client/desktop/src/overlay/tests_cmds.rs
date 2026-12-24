//! 叠加界面的命令入口测试：联机下的输入分流、领地命令排队与种子回执。

use super::tests::rig;

#[test]
fn remote_input_uses_the_chat_parser_without_local_echo_or_side_effects() {
    use super::{NetHudState, Press};
    use mw_chat::{Command, Submitted};
    use winit::keyboard::KeyCode;

    let (mut overlay, mut game, mut ui) = rig();
    overlay.net = Some(NetHudState::connecting());
    overlay.cheats = true;
    let before = game.player().body.pos;
    for line in ["你好", "/tp 7 8 9"] {
        overlay.chat.open(line);
        let Press::Used(Some(submitted)) = overlay.key(KeyCode::Enter, None, false, true) else {
            panic!("聊天输入应交给联机会话处理");
        };
        assert!(matches!(
            &submitted,
            Submitted::Say(_) | Submitted::Command(Command::Tp(_))
        ));
        assert!(overlay.take_swallow());
        // 即便误投给单机入口，也不能提前回显发言或在本地执行命令。
        overlay.submit(submitted, &mut game, &mut ui);
    }
    assert!(overlay.chat.log.is_empty());
    assert_eq!(game.player().body.pos, before);
    assert!(!game.teleporting());
}
#[test]
fn remote_claim_and_team_commands_are_queued_for_server_without_local_effects() {
    use super::{NetHudState, Press};
    use winit::keyboard::KeyCode;

    let (mut overlay, _game, _ui) = rig();
    overlay.net = Some(NetHudState::connecting());
    let cases = [
        "/team north",
        "/team invite 2 member",
        "/claim -1 2",
        "/UNCLAIM",
    ];
    for line in cases {
        overlay.chat.open(line);
        let Press::Used(None) = overlay.key(KeyCode::Enter, None, false, true) else {
            panic!("领地命令应入联机队列：{line}");
        };
        assert!(!overlay.chat.is_open());
        assert!(overlay.take_swallow());
    }
    assert_eq!(overlay.take_remote_claims(), cases);
    assert!(overlay.take_remote_claims().is_empty());
    assert!(overlay.chat.log.is_empty());
}
#[test]
fn the_server_seed_reply_is_shown_and_copied() {
    let (mut o, mut g, _) = rig();
    assert!(o.apply_done("/seed 7 5 standard", &mut g));
    let shown = &o.chat.log.recent(1, 0)[0].text;
    assert!(shown.contains("生成器版本 5"), "{shown}");
    assert!(shown.contains("预设：standard"), "{shown}");
    assert_eq!(o.clipboard.as_deref(), Some("7"));
}
