//! `Ui` 上和任务书有关的登记与打开入口。

use mw_quest::Snapshot;

use super::{QuestScreen, MAX_TRACKED};
use crate::action::UiAction;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 收下宿主给的任务书快照，返回这次新完成的任务标题（供完成提示）。
    pub fn set_quests(&mut self, snapshot: &Snapshot) -> Vec<String> {
        let lang = super::text::lang(&self.settings.locale).to_owned();
        if let Some(adv) = &snapshot.advancements {
            // 首份快照只建立基线，避免重进存档/重连时把历史已解锁进度重弹一遍。
            if self.adv_loaded {
                for node in self.adv_tree.nodes() {
                    if adv.is_unlocked(&node.id) && !self.adv_progress.is_unlocked(&node.id) {
                        self.pending_adv_toasts.push(node.clone());
                    }
                }
            }
            self.adv_progress = adv.clone();
            self.adv_loaded = true;
        }
        if let Some(stats) = &snapshot.stats {
            self.player_stats = stats.clone();
        }
        if let Screen::Menu(menu) = &mut self.screen {
            menu.sync_advancements_stats(
                self.adv_progress.clone(),
                self.player_stats.clone(),
                &lang,
            );
        }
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
                    screen.view.open_groups = self.settings.quest_groups.clone();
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

    /// 生成左上角任务书引导/追踪卡片的只读视图（未收到任务书或无待办时为 `None`）。
    pub fn quest_goal(
        &self,
        items: &mw_items::ItemRegistry,
    ) -> Option<super::tracker::QuestGoalView> {
        self.quests.as_deref()?.hud_goal(items)
    }

    /// 宿主已在左上角展示任务书卡片时，关闭 `draw_hud_with_state` 中的重复追踪条。
    pub fn set_quest_tracker_external(&mut self, external: bool) {
        self.quest_tracker_external = external;
    }

    /// 换世界时丢掉上一本任务书。
    pub fn clear_quests(&mut self) {
        self.quests = None;
        self.adv_progress = mw_quest::AdvProgress::default();
        self.adv_loaded = false;
        self.player_stats = mw_quest::PlayerStats::default();
        self.pending_adv_toasts.clear();
        if matches!(self.screen, Screen::Quests) {
            self.close();
        }
    }

    /// 取出新解锁、待右上角弹窗提示的进度里程碑节点。
    pub fn take_advancement_toasts(&mut self) -> Vec<mw_quest::AdvNode> {
        std::mem::take(&mut self.pending_adv_toasts)
    }

    /// 只读访问当前玩家的进度里程碑账本。
    pub fn advancements_progress(&self) -> &mw_quest::AdvProgress {
        &self.adv_progress
    }

    /// 只读访问当前玩家的行为统计账本。
    pub fn player_stats(&self) -> &mw_quest::PlayerStats {
        &self.player_stats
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
            self.settings.quest_groups = quests.view.open_groups.clone();
        }
        actions
    }
}
