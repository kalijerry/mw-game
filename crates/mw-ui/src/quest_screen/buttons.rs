//! 任务详情底部的按钮。

use mw_quest::{QuestState, Reward, Task};

use super::geom::Layout;
use super::QuestScreen;
use crate::draw::Rect;
use crate::i18n::tr;

/// 详情底部的按钮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Track,
    Claim,
    Submit,
    Check,
}

impl QuestScreen {
    /// 底部按钮和能不能按。
    pub(crate) fn detail_buttons(&self, layout: &Layout) -> Vec<(Act, Rect, String, bool)> {
        let Some(i) = self.view.selected else {
            return Vec::new();
        };
        let q = &self.model.quests[i];
        let mark = self.marks.quests[i];
        let open = mark.state == QuestState::Open;
        let tracked = self.tracked.contains(&q.id);
        let key = if tracked {
            "ui.quest.untrack"
        } else {
            "ui.quest.track"
        };
        let mut acts = vec![(Act::Track, tr(key), true)];
        let wants = |f: fn(&Task) -> bool| q.tasks.iter().any(f);
        if open && wants(|t| matches!(t, Task::Submit { .. })) {
            acts.push((Act::Submit, tr("ui.quest.submit"), true));
        }
        if open && wants(|t| matches!(t, Task::Check {})) {
            acts.push((Act::Check, tr("ui.quest.check"), true));
        }
        if mark.claimable {
            let choices = q
                .rewards
                .iter()
                .filter(|r| matches!(r, Reward::Choice { .. }))
                .count();
            let ready = self.view.picks.len() >= choices
                && self.view.picks.iter().all(|&p| p != usize::MAX);
            acts.push((Act::Claim, tr("ui.quest.claim"), ready));
        }
        let d = layout.detail;
        let w = (d.w - 16.0 - 4.0 * (acts.len() - 1) as f32) / acts.len() as f32;
        acts.into_iter()
            .enumerate()
            .map(|(n, (act, label, on))| {
                let x = d.x + 8.0 + n as f32 * (w + 4.0);
                (act, Rect::new(x, d.bottom() - 28.0, w, 22.0), label, on)
            })
            .collect()
    }
}
