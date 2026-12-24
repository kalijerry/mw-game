//! 聊天框提交的一行：普通聊天、错误提示，以及叠加界面写系统消息的小工具。
//!
//! 命令不在这里执行：单人与联机都经服务端会话，命令由 `voxel_app/remote_chat.rs` 转发。

use super::Overlay;
use crate::gameui::GameUi;
use mw_chat::{Kind, Submitted};
use mw_play::VoxelGame;
use mw_ui::i18n::tr;

impl Overlay {
    /// 处理聊天框提交的一行。带网络会话时直接返回，由 `submit_remote` 处理；
    /// 没有会话时命令不执行。
    pub fn submit(&mut self, what: Submitted, _game: &mut VoxelGame, _ui: &mut GameUi) {
        if self.net.is_some() {
            return;
        }
        match what {
            Submitted::Say(t) => {
                let who = tr("desk.exec.player");
                self.chat
                    .say(Kind::Player, format!("<{who}> {t}"), self.now)
            }
            Submitted::Invalid(e) => self.chat.say(Kind::Error, e, self.now),
            Submitted::Command(_) => {}
        }
    }

    pub(super) fn say_ok(&mut self, text: impl Into<String>) {
        self.ok(text);
    }

    pub(super) fn say_fail(&mut self, text: impl Into<String>) {
        self.fail(text);
    }

    pub(super) fn ok(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::System, text, self.now);
    }

    pub(super) fn fail(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::Error, text, self.now);
    }
}
