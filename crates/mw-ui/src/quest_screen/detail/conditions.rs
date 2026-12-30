//! 根据任务提示绘制详情里的前置和条件行。

use mw_items::ItemRegistry;
use mw_quest::{build_quest_hint, BlockerReason, Quest, QuestHint, QuestState, Task};

use super::{RowHit, Rows, ICON, LINE};
use crate::i18n::{tr, tr_args};
use crate::quest_screen::text::{task_item, task_label, wrap};
use crate::quest_screen::QuestScreen;
use crate::theme::{GOOD, TEXT, TEXT_DIM, WARN};
use crate::widgets::text_width;

fn missing_label(remaining: impl ToString) -> String {
    tr_args("ui.flow.missing", &[("n", &remaining.to_string())])
}

fn condition_label(items: &ItemRegistry, task: &Task) -> String {
    if let Task::Visit {
        dimension,
        at: Some([x, z]),
        radius,
    } = task
    {
        let what = format!("{dimension} ({x} ± {radius}, {z} ± {radius})");
        return tr_args("ui.quest.task.visit", &[("what", &what)]);
    }
    task_label(items, task)
}

impl QuestScreen {
    pub(super) fn selected_hint(&self, quest: &Quest) -> Option<&QuestHint> {
        self.detail_hint
            .get_or_init(|| {
                build_quest_hint(
                    &self.model.book,
                    &self.progress,
                    &quest.id,
                    self.player,
                    false,
                )
            })
            .as_ref()
    }

    pub(super) fn task_rows(
        &self,
        rows: &mut Rows,
        items: &ItemRegistry,
        quest: &Quest,
        state: QuestState,
        hint: Option<&QuestHint>,
    ) {
        rows.head("ui.quest.tasks");
        // 缺口按原条件的顺序生成。
        let mut gaps = hint
            .filter(|_| state == QuestState::Open)
            .into_iter()
            .flat_map(|hint| &hint.reasons)
            .filter_map(|reason| match reason {
                BlockerReason::IncompleteTask {
                    task_key,
                    current,
                    target,
                    remaining,
                } => Some((task_key.as_str(), *current, *target, *remaining)),
                _ => None,
            })
            .peekable();
        for task in &quest.tasks {
            let want = task.target();
            let icon = task_item(items, task);
            let binary = matches!(task, Task::Check {} | Task::Visit { .. });
            let gap = if gaps
                .peek()
                .is_some_and(|&(key, _, target, _)| target == want && key == task.key().as_str())
            {
                gaps.next()
            } else {
                None
            };

            let (row, shown) = if let Some((_, current, _, remaining)) = gap {
                let label = condition_label(items, task);
                let width = if icon.is_some() {
                    rows.at.w - ICON - text_width(&tr("ui.quest.recipe")) - 24.0
                } else {
                    rows.at.w - 2.0
                };
                let mut lines = if binary {
                    wrap(&format!("! {label}"), width)
                } else {
                    wrap(&label, width)
                };
                if !binary {
                    let note = format!("{current}/{want}   {}", missing_label(remaining));
                    lines.extend(wrap(&note, rows.at.w - 2.0));
                }
                (rows.push_lines(ICON + 4.0, lines, WARN), current)
            } else {
                let shown = if state == QuestState::Done {
                    want
                } else {
                    self.progress.count(quest, task)
                };
                let row = rows.push(ICON + 4.0, task_label(items, task), TEXT);
                if !binary {
                    row.side = format!("{shown}/{want}");
                } else if shown >= want {
                    row.side = "✓".into();
                }
                (row, shown)
            };
            row.icon = icon;
            row.hit = icon.map_or(RowHit::None, RowHit::Recipe);
            row.bar = Some(shown as f32 / want.max(1) as f32);
        }
    }

    pub(super) fn prerequisite_rows(
        &self,
        rows: &mut Rows,
        quest: &Quest,
        hint: Option<&QuestHint>,
    ) {
        if quest.requires.is_empty() {
            return;
        }
        match quest.need {
            Some(n) if (n as usize) < quest.requires.len() => {
                rows.y += 6.0;
                let n = n.to_string();
                rows.push(LINE, tr_args("ui.quest.requires_n", &[("n", &n)]), TEXT_DIM);
            }
            _ => rows.head("ui.quest.requires"),
        }
        let missing = hint.and_then(|hint| {
            hint.reasons.iter().find_map(|reason| match reason {
                BlockerReason::MissingRequires { ids, needed } => Some((ids.as_slice(), *needed)),
                _ => None,
            })
        });

        if let Some((_, needed)) = missing {
            let lines = wrap(&missing_label(needed), rows.at.w - 2.0);
            rows.push_lines(LINE, lines, WARN);
        }
        for id in &quest.requires {
            let Some(from) = self.model.index(id) else {
                continue;
            };
            if self.marks.quests[from].concealed {
                continue;
            }
            let done = self.progress.rounds(id) > 0;
            let (mark, color) = if done {
                ("✓", GOOD)
            } else if missing.is_some_and(|(ids, _)| ids.contains(id)) {
                ("›", WARN)
            } else {
                ("›", TEXT)
            };
            let title = self.model.quests[from].title.get(&self.lang);
            let lines = wrap(&format!("{mark} {title}"), rows.at.w - 2.0);
            rows.push_lines(LINE + 2.0, lines, color).hit = RowHit::Jump(from);
        }
    }
}
