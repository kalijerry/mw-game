//! 联机发言只显示服务端广播。命令结论仅作反馈，位置和时间由权威流安装。

use super::{DayClock, Overlay};
use mw_chat::Kind;
use mw_net::{ChatLine, ChatStatus};
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub fn remote_chat(&mut self, lines: Vec<ChatLine>, status: Option<ChatStatus>) {
        for line in lines {
            let who = tr_args("desk.net.player_row", &[("id", &line.player.0.to_string())]);
            self.say(Kind::Player, format!("<{who}> {}", line.text));
        }
        match status {
            None => {}
            Some(ChatStatus::Ok | ChatStatus::Teleport(_)) => self.say_ok(tr("desk.net.chat_ok")),
            Some(ChatStatus::Denied) => self.say_fail(tr("desk.net.chat_denied")),
            Some(ChatStatus::Invalid) => self.say_fail(tr("desk.net.chat_invalid")),
            Some(ChatStatus::Unavailable) => self.say_fail(tr("desk.net.chat_unavailable")),
            Some(ChatStatus::Expired) => self.say_fail(tr("desk.net.chat_expired")),
            Some(ChatStatus::Time(hours)) => {
                let mut clock = DayClock::default();
                clock.set(hours);
                self.say_ok(tr_args("desk.exec.time_now", &[("time", &clock.text())]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{tests::rig, NetHudState, Press};
    use mw_chat::{parse, Submitted};
    use winit::keyboard::KeyCode;

    #[test]
    fn remote_input_never_runs_local_commands_or_echoes_before_broadcast() {
        let (mut overlay, mut game, mut ui) = rig();
        overlay.net = Some(NetHudState::connecting());
        overlay.cheats = true;
        let before = game.player().body.pos;
        for line in ["你好", "/tp 7 8 9", "/server_only 3"] {
            overlay.chat.open(line);
            let Press::Remote(text) = overlay.key(KeyCode::Enter, None, false, true) else {
                panic!("联机应保留输入原文");
            };
            assert_eq!(text, line);
            assert!(overlay.take_swallow());
        }
        overlay.submit(
            Submitted::Command(parse("/tp 7 8 9").unwrap()),
            &mut game,
            &mut ui,
        );
        assert!(overlay.chat.log.is_empty());
        overlay.remote_chat(Vec::new(), Some(ChatStatus::Denied));
        assert_eq!(game.player().body.pos, before);
        assert_eq!(overlay.chat.log.recent(1, 0)[0].kind, Kind::Error);
        overlay.remote_chat(
            vec![ChatLine {
                player: mw_net::PlayerId(8),
                text: "你好".to_owned(),
            }],
            None,
        );
        let line = overlay.chat.log.recent(1, 0)[0];
        assert!(line.text.contains('8') && line.text.ends_with("你好"));
        assert_eq!(line.kind, Kind::Player);
    }
}
