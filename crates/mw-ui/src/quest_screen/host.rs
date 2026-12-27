//! `Ui` 上和任务书有关的登记与打开入口。

use mw_quest::Snapshot;

use super::{QuestScreen, MAX_TRACKED};
use crate::action::UiAction;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 收下宿主给的任务书快照，返回这次新完成的任务标题（供完成提示）。
    pub fn set_quests(&mut self, snapshot: &Snapshot) -> Vec<String> {
        let lang = super::text::lang(&self.settings.locale).to_owned();
        match &mut self.quests {
            Some(screen) => {
                screen.lang = lang;
                screen.update(snapshot)
            }
            None => {
                if let Some(mut screen) = QuestScreen::new(snapshot, self.size) {
                    screen.lang = lang;
                    screen.tracked = self.settings.tracked_quests.clone();
                    screen.tracked.truncate(MAX_TRACKED);
                    self.quests = Some(Box::new(screen));
                }
                Vec::new()
            }
        }
    }

    /// 打开任务书；还没收到任务书时返回 `false`。上次看的章节、位置和选中项保留。
    pub fn open_quests(&mut self) -> bool {
        let lang = super::text::lang(&self.settings.locale).to_owned();
        let size = self.size;
        let Some(screen) = &mut self.quests else {
            return false;
        };
        if screen.size != size {
            screen.size = size;
            screen.show_chapter(screen.view.chapter);
        }
        screen.lang = lang;
        screen.drag = None;
        screen.lookup = None;
        screen.returning = false;
        self.dock.window.close();
        self.screen = Screen::Quests;
        true
    }

    /// 任务书状态；还没收到快照时为 `None`。
    pub fn quests(&self) -> Option<&QuestScreen> {
        self.quests.as_deref()
    }

    /// 换世界时丢掉上一本任务书。
    pub fn clear_quests(&mut self) {
        self.quests = None;
        if matches!(self.screen, Screen::Quests) {
            self.close();
        }
    }

    /// 打开或关上编辑入口（仅管理员）。
    pub fn set_quest_editable(&mut self, on: bool) {
        if let Some(screen) = &mut self.quests {
            screen.editable = on;
        }
    }

    /// 任务里点物品换到配方页；配方页关掉时回到任务书。
    pub(crate) fn quest_lookup(
        &mut self,
        mut actions: Vec<UiAction>,
        data: &Data,
    ) -> Vec<UiAction> {
        let Some(quests) = &mut self.quests else {
            return actions;
        };
        if let Some(item) = quests.lookup.take() {
            self.open_recipes_for(data, item, false);
            if let Some(quests) = &mut self.quests {
                quests.returning = true;
            }
            return actions;
        }
        let closing = actions.contains(&UiAction::Closed);
        if quests.returning && closing && matches!(self.screen, Screen::Recipes(_)) {
            quests.returning = false;
            self.screen = Screen::Quests;
            actions.retain(|a| *a != UiAction::Closed);
        }
        if actions.contains(&UiAction::QuestTracked) {
            self.settings.tracked_quests = quests.tracked.clone();
        }
        actions
    }
}
