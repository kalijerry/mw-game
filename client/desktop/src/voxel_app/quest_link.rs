//! 任务书和服务端之间的传输：定时取状态，发界面上的操作，完成时提示一句。
//!
//! 单机也走进程内的服务端，所以两种玩法是同一条路。

use super::{Instant, Play};
use mw_net::{QuestCommand, QuestSnapshot};
use mw_ui::i18n::tr_args;
use std::time::Duration;

/// 窗口开着时取得勤一些。
const EVERY_OPEN: Duration = Duration::from_millis(500);
const EVERY_CLOSED: Duration = Duration::from_secs(2);

/// 一局游戏里的取数状态。
#[derive(Default)]
pub(super) struct QuestLink {
    asked: Option<Instant>,
}

impl Play {
    pub(super) fn tick_quests(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        let every = match self.vui.ui.quests_open() {
            true => EVERY_OPEN,
            false => EVERY_CLOSED,
        };
        match self.quest_link.asked {
            Some(asked) if asked.elapsed() < every => return,
            // 这一局头一次取：界面上可能还留着上一个世界的任务书。
            None => self.vui.ui.ui.clear_quests(),
            Some(_) => {}
        }
        session.sync_quests(self.quest_revision(), None);
        self.quest_link.asked = Some(Instant::now());
    }

    /// 界面手里那本书的版本，没有为零；界面要整本重取时也会归零。
    fn quest_revision(&self) -> u64 {
        self.vui.ui.ui.quests().map_or(0, |q| q.revision())
    }

    pub(super) fn send_quest(&mut self, command: QuestCommand) {
        if let Some(session) = self.net.as_ref() {
            session.sync_quests(self.quest_revision(), Some(command));
        }
    }

    pub(super) fn adopt_quests(&mut self, snapshot: &QuestSnapshot) {
        for title in self.vui.ui.ui.set_quests(snapshot) {
            self.push_notice(tr_args("ui.quest.completed", &[("title", &title)]));
        }
        let lang = self
            .vui
            .ui
            .ui
            .settings
            .locale
            .split(['_', '-'])
            .next()
            .unwrap_or("zh")
            .to_owned();
        for node in self.vui.ui.ui.take_advancement_toasts() {
            let title = node.title.get(&lang).to_owned();
            self.overlay
                .push_advancement_toast(title, node.frame, node.xp_reward);
        }
    }
}
