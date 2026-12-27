//! 编辑面板：选中任务时改任务，没选中时改章节和整本书。画和点用同一份行。

use mw_items::ItemRegistry;
use mw_quest::{Reward, Task};

use super::super::geom::Layout;
use super::super::text::{item_label, task_label};
use super::picker::TaskKind;
use super::{Cmd, Field, QuestScreen};
use crate::draw::Rect;
use crate::i18n::{tr, tr_args};

const ROW: f32 = 22.0;

pub(crate) struct PanelButton {
    pub(crate) cmd: Cmd,
    pub(crate) rect: Rect,
    pub(super) label: String,
    pub(crate) on: bool,
}

pub(crate) struct Line {
    pub(super) rect: Rect,
    pub(super) text: String,
    pub(super) head: bool,
    /// 这一行是输入框。
    pub(super) field: Option<Field>,
    pub(crate) buttons: Vec<PanelButton>,
}

struct Lines {
    at: Rect,
    y: f32,
    list: Vec<Line>,
    confirm: Option<Cmd>,
}

impl Lines {
    fn line(&mut self, text: String, head: bool) -> &mut Line {
        let rect = Rect::new(self.at.x, self.y, self.at.w, ROW - 2.0);
        self.y += ROW;
        self.list.push(Line {
            rect,
            text,
            head,
            field: None,
            buttons: Vec::new(),
        });
        let last = self.list.len() - 1;
        &mut self.list[last]
    }

    fn head(&mut self, key: &str) {
        self.y += 4.0;
        self.line(tr(key), true);
    }

    fn field(&mut self, field: Field, text: String) {
        let row = self.line(text, false);
        row.field = Some(field);
        let rect = row.rect;
        row.buttons.push(PanelButton {
            cmd: Cmd::Focus(field),
            rect,
            label: String::new(),
            on: true,
        });
    }

    /// 一行等宽按钮。
    fn buttons(&mut self, list: &[(Cmd, &str, bool)]) {
        let confirm = self.confirm;
        let row = self.line(String::new(), false);
        let w = (row.rect.w - 4.0 * (list.len() - 1) as f32) / list.len() as f32;
        for (n, &(cmd, key, on)) in list.iter().enumerate() {
            let rect = Rect::new(row.rect.x + n as f32 * (w + 4.0), row.rect.y, w, row.rect.h);
            let label = if confirm == Some(cmd) {
                tr("ui.quest.edit.confirm")
            } else {
                tr(key)
            };
            row.buttons.push(PanelButton {
                cmd,
                rect,
                label,
                on,
            });
        }
    }

    /// 一行文字，右边几个小方钮。
    fn item(&mut self, text: String, small: &[(Cmd, &str, bool)]) {
        let row = self.line(text, false);
        let mut x = row.rect.right();
        for &(cmd, label, on) in small.iter().rev() {
            x -= 20.0;
            let rect = Rect::new(x, row.rect.y, 18.0, row.rect.h);
            row.buttons.push(PanelButton {
                cmd,
                rect,
                label: label.to_owned(),
                on,
            });
        }
    }
}

impl QuestScreen {
    fn quest_lines(&self, items: &ItemRegistry, lines: &mut Lines) {
        let Some(q) = self.selected_quest() else {
            return;
        };
        lines.head("ui.quest.edit.title");
        lines.field(Field::Title, q.title.get(&self.lang).to_owned());
        lines.head("ui.quest.edit.desc");
        lines.field(Field::Desc, q.desc.get(&self.lang).to_owned());
        lines.head("ui.quest.tasks");
        let many = q.tasks.len() > 1;
        for (n, task) in q.tasks.iter().enumerate() {
            let mut text = task_label(items, task);
            let remove = (Cmd::RemoveTask(n), "×", many);
            if matches!(task, Task::Check {} | Task::Visit { .. }) {
                lines.item(text, &[remove]);
            } else {
                text = format!("{text} ×{}", task.target());
                let less = (Cmd::Count(n, -1), "−", task.target() > 1);
                lines.item(text, &[less, (Cmd::Count(n, 1), "+", true), remove]);
            }
        }
        lines.buttons(&[
            (Cmd::AddTask(TaskKind::Have), "ui.quest.edit.add.have", true),
            (
                Cmd::AddTask(TaskKind::Submit),
                "ui.quest.edit.add.submit",
                true,
            ),
            (
                Cmd::AddTask(TaskKind::Craft),
                "ui.quest.edit.add.craft",
                true,
            ),
        ]);
        lines.buttons(&[
            (
                Cmd::AddTask(TaskKind::Place),
                "ui.quest.edit.add.place",
                true,
            ),
            (
                Cmd::AddTask(TaskKind::Break),
                "ui.quest.edit.add.break",
                true,
            ),
            (Cmd::AddCheck, "ui.quest.edit.add.check", true),
        ]);
        lines.head("ui.quest.rewards");
        for (n, reward) in q.rewards.iter().enumerate() {
            let text = match reward {
                Reward::Item { item, count } => format!("{} ×{count}", item_label(items, item)),
                Reward::Xp { amount } => {
                    tr_args("ui.quest.reward.xp", &[("n", &amount.to_string())])
                }
                Reward::Coins { amount } => {
                    tr_args("ui.quest.reward.coins", &[("n", &amount.to_string())])
                }
                Reward::Choice { options } => {
                    let names: Vec<String> =
                        options.iter().map(|s| item_label(items, &s.item)).collect();
                    format!("{}: {}", tr("ui.quest.reward.choose"), names.join(" / "))
                }
            };
            let remove = (Cmd::RemoveReward(n), "×", true);
            if matches!(reward, Reward::Choice { .. }) {
                lines.item(text, &[remove]);
            } else {
                let less = (Cmd::RewardCount(n, -1), "−", true);
                lines.item(text, &[less, (Cmd::RewardCount(n, 1), "+", true), remove]);
            }
        }
        lines.buttons(&[
            (Cmd::AddItemReward, "ui.quest.edit.add.item", true),
            (Cmd::AddXp, "ui.quest.edit.add.xp", true),
        ]);
        lines.head("ui.quest.requires");
        for (n, id) in q.requires.iter().enumerate() {
            let title = self
                .model
                .index(id)
                .map_or(id.as_str(), |i| self.model.quests[i].title.get(&self.lang));
            lines.item(title.to_owned(), &[(Cmd::Unrequire(n), "×", true)]);
        }
        let link = if self.editor.linking {
            "ui.quest.edit.linking"
        } else {
            "ui.quest.edit.link"
        };
        lines.buttons(&[(Cmd::Link, link, true)]);
        lines.y += 6.0;
        let optional = if q.optional {
            "ui.quest.edit.optional_on"
        } else {
            "ui.quest.edit.optional_off"
        };
        lines.buttons(&[
            (Cmd::Optional, optional, true),
            (Cmd::QuestIcon, "ui.quest.edit.icon", true),
        ]);
        lines.buttons(&[(Cmd::DeleteQuest, "ui.quest.edit.delete_quest", true)]);
    }

    fn book_lines(&self, lines: &mut Lines) {
        if let Some(chapter) = self.shown_chapter() {
            lines.head("ui.quest.edit.chapter");
            lines.field(
                Field::ChapterTitle,
                chapter.title.get(&self.lang).to_owned(),
            );
            lines.buttons(&[
                (Cmd::NewQuest, "ui.quest.edit.new_quest", true),
                (Cmd::ChapterIcon, "ui.quest.edit.icon", true),
            ]);
            lines.buttons(&[(Cmd::DeleteChapter, "ui.quest.edit.delete_chapter", true)]);
        }
        lines.head("ui.quest.edit.book");
        lines.buttons(&[(Cmd::NewChapter, "ui.quest.edit.new_chapter", true)]);
        lines.buttons(&[(Cmd::DropDefaults, "ui.quest.edit.drop", true)]);
        lines.buttons(&[(Cmd::RestoreDefaults, "ui.quest.edit.restore", true)]);
    }

    /// 面板的全部行和超出面板的高度。
    pub(crate) fn editor_lines(&self, items: &ItemRegistry, layout: &Layout) -> (Vec<Line>, f32) {
        let body = Self::detail_body(layout);
        let top = body.y - self.view.detail_scroll;
        let mut lines = Lines {
            at: body,
            y: top,
            list: Vec::new(),
            confirm: self.editor.confirm,
        };
        if self.view.selected.is_some() {
            self.quest_lines(items, &mut lines);
        } else {
            self.book_lines(&mut lines);
        }
        let overflow = (lines.y - top - body.h).max(0.0);
        (lines.list, overflow)
    }
}
