//! 屏幕边上的任务追踪条：最多三条，列出没做完的条件。

use mw_items::ItemRegistry;
use mw_quest::QuestState;

use super::text::{task_label, wrap};
use super::QuestScreen;
use crate::bookmark_rail::truncate_text;
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::tr;
use crate::theme::*;
use crate::widgets::text_width;

const WIDTH: f32 = 200.0;
const LINE: f32 = 15.0;
const MAX_GOAL_TASKS: usize = 3;

/// 左上角任务书引导/追踪卡片的只读展示数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestGoalView {
    /// 卡片标题（自动引导时为章节与进度，手动追踪时为任务书标题）。
    pub title: String,
    /// 卡片正文（逐行任务名、条件与实时计数）。
    pub body: String,
    /// 是否来自玩家手动追踪的任务（`false` 表示自动挑选的下一步任务）。
    pub tracked: bool,
}

struct Line {
    text: String,
    side: String,
    title: bool,
}

impl QuestScreen {
    fn quest_status_lines(
        &self,
        items: &ItemRegistry,
        q: &mw_quest::Quest,
        mark: super::model::Mark,
    ) -> Vec<String> {
        if mark.claimable {
            return vec![tr("ui.quest.state.claimable")];
        }
        if mark.state == QuestState::Done {
            return vec![format!("{} ✓", tr("ui.quest.state.done"))];
        }
        let pending: Vec<String> = q
            .tasks
            .iter()
            .filter_map(|t| {
                let have = self.progress.count(q, t);
                (have < t.target())
                    .then(|| format!("{} {have}/{}", task_label(items, t), t.target()))
            })
            .collect();
        if pending.is_empty() {
            let key = if mark.state == QuestState::Locked {
                "ui.quest.state.locked"
            } else {
                "ui.quest.state.done"
            };
            return vec![tr(key)];
        }
        let overflow = pending.len().saturating_sub(MAX_GOAL_TASKS);
        let mut lines: Vec<String> = pending.into_iter().take(MAX_GOAL_TASKS).collect();
        if overflow > 0 {
            lines.push(format!("+{overflow}"));
        }
        lines
    }

    fn next_recommended(&self) -> Option<(usize, usize)> {
        let find = |pred: fn(&mw_quest::Quest, &super::model::Mark) -> bool| {
            self.model.views.iter().enumerate().find_map(|(c, view)| {
                view.quests.iter().copied().find_map(|i| {
                    let q = &self.model.quests[i];
                    let mark = self.marks.quests[i];
                    (!mark.concealed && pred(q, &mark)).then_some((c, i))
                })
            })
        };
        find(|q, m| !q.optional && m.claimable)
            .or_else(|| find(|q, m| !q.optional && m.state == QuestState::Open))
            .or_else(|| find(|_, m| m.claimable))
            .or_else(|| find(|_, m| m.state == QuestState::Open))
    }

    /// 生成左上角任务书引导/追踪卡片数据：优先展示玩家手动追踪的任务，
    /// 否则自动挑选下一个可领奖或进行中的非隐藏任务。
    pub fn hud_goal(&self, items: &ItemRegistry) -> Option<QuestGoalView> {
        let tracked: Vec<(&mw_quest::Quest, super::model::Mark)> = self
            .tracked
            .iter()
            .filter_map(|id| {
                let i = self.model.index(id)?;
                let mark = self.marks.quests[i];
                (!mark.concealed).then_some((&self.model.quests[i], mark))
            })
            .collect();
        if let [(q, mark)] = tracked.as_slice() {
            return Some(QuestGoalView {
                title: format!("{} · {}", tr("ui.quest.title"), q.title.get(&self.lang)),
                body: self.quest_status_lines(items, q, *mark).join("\n"),
                tracked: true,
            });
        }
        if !tracked.is_empty() {
            let mut body = Vec::new();
            for (q, mark) in tracked {
                body.push(q.title.get(&self.lang).to_owned());
                body.extend(self.quest_status_lines(items, q, mark));
            }
            return Some(QuestGoalView {
                title: tr("ui.quest.title"),
                body: body.join("\n"),
                tracked: true,
            });
        }
        let (chapter_idx, quest_idx) = self.next_recommended()?;
        let chapter = &self.model.chapters[chapter_idx];
        let tally = self.marks.chapters[chapter_idx];
        let q = &self.model.quests[quest_idx];
        let mark = self.marks.quests[quest_idx];
        let title = if tally.total > 0 {
            format!(
                "{} {}/{}",
                chapter.title.get(&self.lang),
                tally.done,
                tally.total
            )
        } else {
            chapter.title.get(&self.lang).to_owned()
        };
        let mut body = Vec::with_capacity(1 + MAX_GOAL_TASKS);
        body.push(q.title.get(&self.lang).to_owned());
        body.extend(self.quest_status_lines(items, q, mark));
        Some(QuestGoalView {
            title,
            body: body.join("\n"),
            tracked: false,
        })
    }

    fn tracker_lines(&self, items: &ItemRegistry) -> Vec<Line> {
        let mut lines = Vec::new();
        for id in &self.tracked {
            let Some(i) = self.model.index(id) else {
                continue;
            };
            let q = &self.model.quests[i];
            let mark = self.marks.quests[i];
            if mark.concealed {
                continue;
            }
            let title = |text: &str| Line {
                text: text.to_owned(),
                side: String::new(),
                title: true,
            };
            let plain = |text: String, side: String| Line {
                text,
                side,
                title: false,
            };
            for part in wrap(q.title.get(&self.lang), WIDTH - 12.0) {
                lines.push(title(&part));
            }
            if mark.state == QuestState::Done {
                lines.push(plain(tr("ui.quest.state.done"), "✓".into()));
                continue;
            }
            for t in &q.tasks {
                let have = self.progress.count(q, t);
                if have < t.target() {
                    let side = format!("{have}/{}", t.target());
                    lines.push(plain(task_label(items, t), side));
                }
            }
        }
        lines
    }

    /// 画在 `avoid` 之外的右上角，返回占用的外框。
    pub(crate) fn draw_tracker(
        &self,
        items: &ItemRegistry,
        size: (f32, f32),
        survival: bool,
        avoid: &[Rect],
        out: &mut DrawList,
    ) -> Option<Rect> {
        let lines = self.tracker_lines(items);
        if lines.is_empty() {
            return None;
        }
        let h = 8.0 + LINE * lines.len() as f32;
        let area = crate::hud_tracker::place_tracker(size, WIDTH, h, survival, avoid)?;
        out.skin("panel_hud", area, |out| {
            out.fill(area, PANEL.with_alpha(190));
        });
        out.push_clip(area);
        for (n, line) in lines.into_iter().enumerate() {
            let y = area.y + 4.0 + LINE * n as f32;
            let color = if line.title { ACCENT } else { TEXT };
            let side_w = text_width(&line.side) + 6.0;
            let x = area.x + if line.title { 6.0 } else { 12.0 };
            let text = truncate_text(&line.text, area.right() - x - side_w);
            out.text(x, y, text, TEXT_SIZE, color, Align::Left);
            out.text(
                area.right() - 6.0,
                y,
                line.side,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Right,
            );
        }
        out.pop_clip();
        Some(area)
    }
}
