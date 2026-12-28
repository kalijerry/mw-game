//! 右侧任务详情：说明、完成条件与进度、前置、奖励和操作按钮。
//! 先排成行，画和点用同一份。

use mw_items::{ItemId, ItemRegistry};
use mw_quest::{QuestState, Reward, Task};

use super::geom::Layout;
use super::text::{item_label, task_item, task_label, wrap};
use super::QuestScreen;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::theme::*;
use crate::widgets::{button, text_width};

const LINE: f32 = 16.0;
const ICON: f32 = 22.0;

/// 点一行会怎样。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowHit {
    None,
    Recipe(ItemId),
    Jump(usize),
    /// 第几个多选一奖励的第几项。
    Pick(usize, usize),
}

pub(crate) struct Row {
    pub(crate) rect: Rect,
    pub(crate) text: String,
    color: Color,
    icon: Option<ItemId>,
    side: String,
    bar: Option<f32>,
    chosen: bool,
    pub(crate) hit: RowHit,
}

struct Rows {
    at: Rect,
    y: f32,
    list: Vec<Row>,
}

impl Rows {
    fn push(&mut self, h: f32, text: String, color: Color) -> &mut Row {
        let rect = Rect::new(self.at.x, self.y, self.at.w, h);
        self.y += h;
        self.list.push(Row {
            rect,
            text,
            color,
            icon: None,
            side: String::new(),
            bar: None,
            chosen: false,
            hit: RowHit::None,
        });
        let last = self.list.len() - 1;
        &mut self.list[last]
    }

    fn head(&mut self, key: &str) {
        self.y += 6.0;
        self.push(LINE, tr(key), TEXT_DIM);
    }
}

impl QuestScreen {
    /// 详情里能滚动的部分。
    pub(super) fn detail_body(layout: &Layout) -> Rect {
        let d = layout.detail;
        Rect::new(d.x + 8.0, d.y + 6.0, d.w - 16.0, d.h - 40.0)
    }

    pub(crate) fn detail_rows(&self, items: &ItemRegistry, layout: &Layout) -> (Vec<Row>, f32) {
        let body = Self::detail_body(layout);
        let mut rows = Rows {
            at: body,
            y: body.y - self.view.detail_scroll,
            list: Vec::new(),
        };
        let Some(i) = self.view.selected else {
            return (rows.list, 0.0);
        };
        let top = rows.y;
        let q = &self.model.quests[i];
        let mark = self.marks.quests[i];
        for line in wrap(q.title.get(&self.lang), body.w) {
            rows.push(LINE + 2.0, line, ACCENT);
        }
        let (key, color) = match mark.state {
            _ if mark.claimable => ("ui.quest.state.claimable", ENERGY),
            QuestState::Done => ("ui.quest.state.done", GOOD),
            QuestState::Open => ("ui.quest.state.open", TEXT_DIM),
            QuestState::Locked => ("ui.quest.state.locked", WARN),
        };
        let mut state = tr(key);
        if q.optional {
            state = format!("{state} · {}", tr("ui.quest.optional"));
        }
        if q.repeat_ms.is_some() {
            state = format!("{state} · {}", tr("ui.quest.repeatable"));
        }
        rows.push(LINE, state, color);
        let desc = q.desc.get(&self.lang);
        if !desc.is_empty() {
            rows.y += 4.0;
            for line in wrap(desc, body.w) {
                rows.push(LINE, line, TEXT);
            }
        }
        rows.head("ui.quest.tasks");
        for task in &q.tasks {
            let have = self.progress.count(q, task);
            let want = task.target();
            let done = mark.state == QuestState::Done || have >= want;
            let shown = if done { want } else { have };
            let icon = task_item(items, task);
            let row = rows.push(ICON + 4.0, task_label(items, task), TEXT);
            row.icon = icon;
            row.hit = icon.map_or(RowHit::None, RowHit::Recipe);
            if !matches!(task, Task::Check {} | Task::Visit { .. }) {
                row.side = format!("{shown}/{want}");
            } else if done {
                row.side = "✓".into();
            }
            row.bar = Some(shown as f32 / want.max(1) as f32);
        }
        if !q.requires.is_empty() {
            match q.need {
                Some(n) if (n as usize) < q.requires.len() => {
                    rows.y += 6.0;
                    let n = n.to_string();
                    rows.push(LINE, tr_args("ui.quest.requires_n", &[("n", &n)]), TEXT_DIM);
                }
                _ => rows.head("ui.quest.requires"),
            }
            for id in &q.requires {
                let Some(from) = self.model.index(id) else {
                    continue;
                };
                if self.marks.quests[from].concealed {
                    continue;
                }
                let done = self.progress.rounds(id) > 0;
                let title = self.model.quests[from].title.get(&self.lang);
                let mark = if done { "✓" } else { "›" };
                let row = rows.push(LINE + 2.0, format!("{mark} {title}"), TEXT);
                if done {
                    row.color = GOOD;
                }
                row.hit = RowHit::Jump(from);
            }
        }
        if !q.rewards.is_empty() {
            rows.head("ui.quest.rewards");
            let mut choice = 0;
            for reward in &q.rewards {
                match reward {
                    Reward::Item { item, count } => {
                        let id = items.id(item);
                        let name = item_label(items, item);
                        let row = rows.push(ICON + 2.0, format!("{name} ×{count}"), TEXT);
                        row.icon = id;
                        row.hit = id.map_or(RowHit::None, RowHit::Recipe);
                    }
                    Reward::Xp { amount } => {
                        let n = amount.to_string();
                        rows.push(LINE, tr_args("ui.quest.reward.xp", &[("n", &n)]), TEXT);
                    }
                    Reward::Coins { amount } => {
                        let n = amount.to_string();
                        rows.push(LINE, tr_args("ui.quest.reward.coins", &[("n", &n)]), TEXT);
                    }
                    Reward::Choice { options } => {
                        rows.push(LINE, tr("ui.quest.reward.choose"), TEXT_DIM);
                        for (n, stack) in options.iter().enumerate() {
                            let name = item_label(items, &stack.item);
                            let text = format!("{name} ×{}", stack.count);
                            let row = rows.push(ICON + 2.0, text, TEXT);
                            row.icon = items.id(&stack.item);
                            row.chosen = self.view.picks.get(choice) == Some(&n);
                            row.hit = RowHit::Pick(choice, n);
                        }
                        choice += 1;
                    }
                }
            }
        }
        let overflow = (rows.y - top - body.h).max(0.0);
        (rows.list, overflow)
    }

    pub(crate) fn draw_detail(&self, items: &ItemRegistry, layout: &Layout, out: &mut DrawList) {
        if self.view.selected.is_none() {
            return;
        }
        let d = layout.detail;
        out.fill(d, PANEL);
        out.frame(d, PANEL_EDGE, 2.0);
        let body = Self::detail_body(layout);
        out.push_clip(body);
        for row in self.detail_rows(items, layout).0 {
            let r = row.rect;
            if body.intersect(r).is_none() {
                continue;
            }
            let hover = row.hit != RowHit::None && r.contains(self.pointer.0, self.pointer.1);
            if hover || row.chosen {
                out.fill(r, SLOT_HOVER);
            }
            if row.chosen {
                out.frame(r, ACCENT, 2.0);
            }
            let mut x = r.x + 2.0;
            if let Some(id) = row.icon {
                let cell = Rect::new(x, r.y + 1.0, ICON, ICON);
                out.fill(cell, SLOT);
                out.item(cell.inset(2.0), id, Color::rgb(items.get(id).color));
                x += ICON + 6.0;
            }
            let mut side_w = if row.side.is_empty() {
                0.0
            } else {
                text_width(&row.side) + 8.0
            };
            // 能查配方的行挂一个小按钮样子的标记，整行都能点。
            if matches!(row.hit, RowHit::Recipe(_)) {
                let label = tr("ui.quest.recipe");
                let w = text_width(&label) + 10.0;
                let chip = Rect::new(r.right() - side_w - w - 2.0, r.y + 3.0, w, ICON - 4.0);
                button(out, chip, &label, hover, true);
                side_w += w + 6.0;
            }
            let y = r.y + if row.icon.is_some() { 6.0 } else { 2.0 };
            let room = r.right() - x - side_w;
            let text = crate::bookmark_rail::truncate_text(&row.text, room);
            out.text(x, y, text, TEXT_SIZE, row.color, Align::Left);
            if !row.side.is_empty() {
                out.text(
                    r.right() - 2.0,
                    y,
                    row.side,
                    TEXT_SIZE,
                    row.color,
                    Align::Right,
                );
            }
            if let Some(f) = row.bar {
                let bar = Rect::new(r.x + 2.0, r.bottom() - 2.0, r.w - 4.0, 2.0);
                out.fill(bar, SLOT);
                out.fill(Rect::new(bar.x, bar.y, bar.w * f, bar.h), GOOD);
            }
        }
        out.pop_clip();
        for (_, rect, label, on) in self.detail_buttons(layout) {
            let hover = rect.contains(self.pointer.0, self.pointer.1);
            button(out, rect, &label, hover, on);
        }
    }
}
